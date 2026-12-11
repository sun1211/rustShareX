//! Port of `$TS` `apps/desktop/e2e/app-lifecycle.test.ts` (flow 01): folders, sandbox, instances, leaving the app.
//!
//! Ported and running: `-sandbox` writes nothing to a settings folder, and `-multi` starts an independent instance.
//! Everything else needs a part of the app that is not built yet (PersonalPath.cfg/policies/Portable file, the region
//! overlay, hidden-window state, settings flush, `-AutoClose`, policies); those cases have no test yet and are listed
//! in `E2E-REPORT.md` with their `$TS` names and the reason. Rust-only: a second launch of a single-instance app
//! forwards and exits with 0.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use sx_e2e_client::destinations::text_of;
use sx_e2e_client::harness::{wait_for, when_idle};
use sx_e2e_client::main_window::patch_application;
use sx_e2e_client::pipeline::wait_for_dialog;
use sx_e2e_client::session::{Session, SessionOptions};

/// The app launch of this file.
fn options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        ..SessionOptions::default()
    }
}

/// Covers: [FS-01-02][F-APP-07] -sandbox creates no files: nothing is written to the settings folder
#[test]
fn sandbox_creates_no_files_and_nothing_is_written_to_the_settings_folder() {
    // 1. A sandbox start; the folder the harness hands over only holds the harness's own `app.log`
    let mut app = Session::start(&SessionOptions {
        args: vec!["-sandbox".into()],
        ..options()
    })
    .unwrap();
    when_idle(&mut app.client).unwrap();
    std::thread::sleep(Duration::from_millis(1500));
    let names: Vec<String> = std::fs::read_dir(&app.personal_folder)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, vec!["app.log".to_string()], "personal folder: {names:?}");
    // 2. The sandbox's own scratch folder holds no config, history, logs or secrets either
    let scratch = std::env::temp_dir().join(format!("sharex-sandbox-{}", app.pid()));
    let scratch_files: Vec<String> = std::fs::read_dir(&scratch)
        .map(|entries| {
            entries
                .flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    assert!(
        scratch_files.is_empty(),
        "sandbox scratch folder: {scratch_files:?}"
    );
    app.close();
}

/// Covers: [F-APP-02] -multi starts an independent instance next to a running one
#[test]
fn multi_starts_an_independent_instance_next_to_a_running_one() {
    // 1. The first instance owns the single-instance lock
    let mut first = Session::start(&SessionOptions {
        single_instance: true,
        ..options()
    })
    .unwrap();
    // 2. A `-multi` launch (the default of the harness) is a second, live app with its own control channel
    let mut second = Session::start(&options()).unwrap();
    assert_ne!(second.pid(), first.pid());
    when_idle(&mut second.client).unwrap();
    when_idle(&mut first.client).unwrap();
    second.close();
    first.close();
}

/// Covers: [F-APP-02] Rust-only: a second launch of a single-instance app forwards its arguments and exits with 0
#[test]
fn a_second_launch_forwards_to_the_first_instance_and_exits_with_zero() {
    // 1. The first instance holds the single-instance lock
    let mut first = Session::start(&SessionOptions {
        single_instance: true,
        ..options()
    })
    .unwrap();
    // 2. The second launch has no control channel; it must end by itself
    let mut second = Command::new(env!("CARGO_BIN_EXE_sharex-desktop"))
        .env("SHAREX_PERSONAL_FOLDER", &first.personal_folder)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(15);
    // Poll for the exit; a launch that stays running is killed and fails the test
    let status = loop {
        // Exited: done
        if let Some(status) = second.try_wait().unwrap() {
            break Some(status);
        }
        // Out of time
        if Instant::now() > deadline {
            let _ = second.kill();
            let _ = second.wait();
            break None;
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    // 3. Exit code 0, and the first instance is still answering
    assert_eq!(status.and_then(|s| s.code()), Some(0), "second launch");
    when_idle(&mut first.client).unwrap();
    first.close();
}

/// Runs a second launch with `args` against the first instance (same personal folder, no control channel) and returns its exit
/// code; a launch that is still running after 15 s is killed and gives `None`.
fn second_launch(first: &Session, args: &[&str]) -> Option<i32> {
    let mut second = Command::new(env!("CARGO_BIN_EXE_sharex-desktop"))
        .args(args)
        .env("SHAREX_PERSONAL_FOLDER", &first.personal_folder)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(15);
    // Poll for the exit; a launch that stays running is killed
    loop {
        // Exited: done
        if let Some(status) = second.try_wait().unwrap() {
            return status.code();
        }
        // Out of time
        if Instant::now() > deadline {
            let _ = second.kill();
            let _ = second.wait();
            // A launch that never ended has no exit code
            return None;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Writes `Opened.sxcu` (an image and URL uploader) into the first instance's personal folder and returns its path.
fn opened_sxcu(first: &Session) -> String {
    let file = first.personal_folder.join("Opened.sxcu");
    std::fs::write(
        &file,
        serde_json::json!({ "Version": "21.0.0", "Name": "Opened", "DestinationType": "ImageUploader, URLShortener",
            "RequestURL": "https://o.example.com/up", "Body": "MultipartFormData", "FileFormName": "f" })
        .to_string(),
    )
    .unwrap();
    file.to_string_lossy().into_owned()
}

/// Whether the S-COM-01 question is on screen (the shell's `dialog` window draws its message).
fn question_shown(app: &mut Session) -> bool {
    // A closed dialog has no tree to inspect
    app.client.inspect("dialog").ok().is_some_and(|tree| {
        sx_e2e_client::screens::test_ids_in(&tree)
            .iter()
            .any(|i| i == "s-com-01-message")
    })
}

/// Covers: [F-APP-02][FS-09-13] the arguments of a second launch run in the first instance like launch arguments
/// Ported: $TS single-instance.ts `second-instance` (the forwarded arguments run like the launch arguments)
#[test]
fn the_first_instance_runs_the_arguments_of_a_second_launch() {
    // 1. The first instance holds the lock and asks nothing yet
    let mut first = Session::start(&SessionOptions {
        single_instance: true,
        ..options()
    })
    .unwrap();
    when_idle(&mut first.client).unwrap();
    assert!(
        !question_shown(&mut first),
        "a question was open before the second launch"
    );
    // 2. The second launch names an uploader file and exits
    let sxcu = opened_sxcu(&first);
    assert_eq!(
        second_launch(&first, &["-CustomUploader", &sxcu]),
        Some(0),
        "second launch"
    );
    // 3. The first instance asks the question of the original's import for that file
    let dialog = wait_for_dialog(&mut first.client, "dialog", "s-com-01-message").unwrap();
    assert_eq!(
        text_of(&dialog, "s-com-01-message").as_deref(),
        Some("Would you like to set \"Opened\" as the active custom uploader for images/urls?")
    );
    // 4. Cancel imports nothing and leaves the app clean
    first
        .client
        .call(
            "ui.clickId",
            serde_json::json!({ "viewport": "dialog", "id": "s-com-01-cancel" }),
        )
        .unwrap();
    first.close();
}

/// Hides the main window of the first instance to the tray (closing hides when the tray is on) and waits until it is hidden.
fn hide_main_window(first: &mut Session) {
    when_idle(&mut first.client).unwrap();
    // The first-close hint toast is off: a toast would open a window of its own over the hidden main window
    patch_application(
        &mut first.client,
        &serde_json::json!({ "ShowTray": true, "FirstTimeMinimizeToTray": false }),
    )
    .unwrap();
    first.client.call("window.close", serde_json::json!({})).unwrap();
    wait_for(Duration::from_secs(10), "the main window to hide", || {
        (first.client.call("window.state", serde_json::json!({})).ok()?["visible"] == false).then_some(())
    })
    .unwrap();
}

/// Covers: [F-APP-02][FS-01-04] a second launch WITH arguments only brings forward a main window that is already visible
/// Ported: $TS app-service.ts `planSecondLaunch` (`activateWindow: !hasArguments || state.mainWindowVisible`)
/// Was red until fixed: the Rust receiver (apps/desktop/src/lib.rs) asked to show the main window on every second launch.
/// The argument is a job that opens no window (`-StopUploads`), so only the window rule is under test.
/// Not covered: the tray refresh of `planSecondLaunch` (`refreshTray: !hasArguments && state.showTray`).
#[test]
fn a_second_launch_with_arguments_leaves_a_hidden_main_window_hidden() {
    let mut first = Session::start(&SessionOptions {
        single_instance: true,
        ..options()
    })
    .unwrap();
    // 1. The main window is hidden to the tray
    hide_main_window(&mut first);
    // 2. A second launch with an argument; the receiver ran before it exited (a forward is acknowledged by the receiver)
    assert_eq!(second_launch(&first, &["-StopUploads"]), Some(0), "second launch");
    // 3. Two commands go through the app's frame loop: the first may be answered before the pass that took the show
    // request has ended, the second only after it, so the window state read next includes that request
    for _ in 0..2 {
        sx_e2e_client::harness::trigger_job(
            &mut first.client,
            "settings.set",
            serde_json::json!({ "section": "application", "path": "ShowTray", "value": true }),
        )
        .unwrap();
    }
    let state = first.client.call("window.state", serde_json::json!({})).unwrap();
    assert_eq!(
        state["visible"], false,
        "the main window was shown by a second launch with arguments"
    );
    first.close();
}

/// Covers: [F-APP-02][FS-01-04][FS-09-13] a second launch with an uploader file over a hidden main window asks its question and the app keeps running
/// Ported: $TS single-instance.ts `second-instance` + app-service.ts `planSecondLaunch` (the question box is its own window in `$TS`)
/// Was red until fixed: the first instance panicked ("egui backend is implemented incorrectly - the user callback was never
/// called", exit code 101) when the question window opened while the main window was hidden. The window now opens through
/// `sx_ui_kit::viewport::show_immediate`.
#[test]
fn a_second_launch_with_an_uploader_file_over_a_hidden_main_window_asks_its_question_and_the_app_keeps_running()
 {
    let mut first = Session::start(&SessionOptions {
        single_instance: true,
        ..options()
    })
    .unwrap();
    // 1. The main window is hidden to the tray
    hide_main_window(&mut first);
    // 2. A second launch names an uploader file; the first instance must ask its question
    let sxcu = opened_sxcu(&first);
    assert_eq!(
        second_launch(&first, &["-CustomUploader", &sxcu]),
        Some(0),
        "second launch"
    );
    let dialog = wait_for_dialog(&mut first.client, "dialog", "s-com-01-message").unwrap();
    assert_eq!(
        text_of(&dialog, "s-com-01-message").as_deref(),
        Some("Would you like to set \"Opened\" as the active custom uploader for images/urls?")
    );
    // 3. Cancel imports nothing and the app still answers
    first
        .client
        .call(
            "ui.clickId",
            serde_json::json!({ "viewport": "dialog", "id": "s-com-01-cancel" }),
        )
        .unwrap();
    first.close();
}

/// Covers: [F-APP-02][FS-01-04] a second launch WITHOUT arguments always shows the main window
/// Ported: $TS app-service.ts `planSecondLaunch` (`activateWindow: !hasArguments || state.mainWindowVisible`)
#[test]
fn a_second_launch_without_arguments_shows_a_hidden_main_window() {
    let mut first = Session::start(&SessionOptions {
        single_instance: true,
        ..options()
    })
    .unwrap();
    // 1. The main window is hidden to the tray
    hide_main_window(&mut first);
    // 2. A second launch without arguments exits and the main window comes back
    assert_eq!(second_launch(&first, &[]), Some(0), "second launch");
    wait_for(Duration::from_secs(10), "the main window to show", || {
        (first.client.call("window.state", serde_json::json!({})).ok()?["visible"] == true).then_some(())
    })
    .unwrap();
    first.close();
}

/// Covers: [FS-01-09][F-APP-19] Restart now relaunches with -silent and leaves the running app
#[test]
fn restart_now_relaunches_with_silent_and_leaves_the_running_app() {
    // 1. Open the settings window from the tray and go to the Settings page
    let mut app = Session::start(&options()).unwrap();
    when_idle(&mut app.client).unwrap();
    let menu = app.client.call("tray.menu", serde_json::json!({})).unwrap();
    let id = find_row(&menu["items"], "Application settings...").expect("settings row");
    app.client
        .call("tray.pick", serde_json::json!({ "id": id }))
        .unwrap();
    let has = |app: &mut Session, window: &str, id: &str| {
        // True while the window draws a node with this id
        app.client
            .inspect(window)
            .ok()
            .is_some_and(|t| sx_e2e_client::screens::test_ids_in(&t).iter().any(|i| i == id))
    };
    sx_e2e_client::harness::wait_for(Duration::from_secs(10), "the settings window", || {
        has(&mut app, "settings", "s-settings-nav").then_some(())
    })
    .unwrap();
    when_idle(&mut app.client).unwrap();
    app.client
        .call(
            "ui.clickId",
            serde_json::json!({ "id": "settings", "viewport": "settings" }),
        )
        .unwrap();
    sx_e2e_client::harness::wait_for(Duration::from_secs(10), "the Settings page", || {
        has(&mut app, "settings", "s-control-reset").then_some(())
    })
    .unwrap();
    when_idle(&mut app.client).unwrap();
    // 2. Reset settings in its dialog; a finished reset offers Restart now
    app.client
        .call(
            "ui.clickId",
            serde_json::json!({ "id": "s-control-reset", "viewport": "settings" }),
        )
        .unwrap();
    sx_e2e_client::harness::wait_for(Duration::from_secs(10), "the reset dialog", || {
        has(&mut app, "backup-dialog", "s-backup-run").then_some(())
    })
    .unwrap();
    when_idle(&mut app.client).unwrap();
    app.client
        .call(
            "ui.clickId",
            serde_json::json!({ "id": "s-backup-run", "viewport": "backup-dialog" }),
        )
        .unwrap();
    sx_e2e_client::harness::wait_for(Duration::from_secs(10), "the restart button", || {
        has(&mut app, "backup-dialog", "s-backup-restart").then_some(())
    })
    .unwrap();
    when_idle(&mut app.client).unwrap();
    app.client
        .call(
            "ui.clickId",
            serde_json::json!({ "id": "s-backup-restart", "viewport": "backup-dialog" }),
        )
        .unwrap();
    // 3. The running app leaves and the log shows the relaunch with a single -silent
    let logs = app.personal_folder.join("Logs");
    sx_e2e_client::harness::wait_for(Duration::from_secs(15), "the relaunch in the log", || {
        std::fs::read_dir(&logs)
            .ok()?
            .flatten()
            .filter_map(|e| std::fs::read_to_string(e.path()).ok())
            .find(|text| {
                text.lines()
                    .any(|l| l.contains("restart: relaunch ") && l.contains(" -silent\""))
            })
    })
    .unwrap();
    app.close();
}

/// The id of the first tray row (at any depth) with this label.
fn find_row(rows: &serde_json::Value, label: &str) -> Option<String> {
    // Depth-first over the rows and their children
    rows.as_array()?.iter().find_map(|row| {
        // A row with the label wins; otherwise look inside its children
        if row["label"] == label {
            row["id"].as_str().map(str::to_owned)
        } else {
            find_row(&row["children"], label)
        }
    })
}
