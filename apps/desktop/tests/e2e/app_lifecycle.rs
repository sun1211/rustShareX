//! Port of `$TS` `apps/desktop/e2e/app-lifecycle.test.ts` (flow 01): folders, sandbox, instances, leaving the app.
//!
//! Ported and running: `-sandbox` writes nothing to a settings folder, `-multi` starts an independent instance, the order
//! of the six personal-folder rules (R-06), `-AutoClose` (R-05) and the remembered main-window bounds (R-07). Everything
//! else needs a part of the app that is not built yet (the region overlay, hidden-window state, settings flush, policies);
//! those cases have no test yet and are listed in `E2E-REPORT.md` with their `$TS` names and the reason. Rust-only: a
//! second launch of a single-instance app forwards and exits with 0.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};
use sx_e2e_client::destinations::text_of;
use sx_e2e_client::editor::answer_dialog;
use sx_e2e_client::harness::{trigger_job, wait_for, when_idle};
use sx_e2e_client::hotkeys::DEFAULTS;
use sx_e2e_client::main_window::patch_application;
use sx_e2e_client::mock_http::{MockReply, MockServer};
use sx_e2e_client::pipeline::{accelerators_of, press_accelerator, start_capture, wait_for_dialog};
use sx_e2e_client::screens::texts_in;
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

/// Starts the app on a folder that holds `config`, with `args`, and waits up to `within` for the log line `needle`; the app is
/// stopped and its folder removed before the answer. A start that hides its window never settles for the control channel, so
/// this reads the app's own log (written when the main window hides itself).
fn log_has_line_after_start(args: &[&str], config: &str, needle: &str, within: Duration) -> bool {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    // One folder per launch, so parallel tests never share a personal folder
    let folder = std::env::temp_dir().join(format!(
        "sharex-silent-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::SeqCst)
    ));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("ApplicationConfig.json"), config).unwrap();
    let log_path = folder.join("app.log");
    let log = std::fs::File::create(&log_path).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_sharex-desktop"));
    command
        .args(args)
        .arg("-multi")
        .env("SHAREX_PERSONAL_FOLDER", &folder)
        .env("SHAREX_DOCUMENTS_FOLDER", folder.join("Documents"))
        .env("SHAREX_E2E_SHELL_STUB", "1")
        // The app ends itself if this test process dies without cleaning up
        .env("SHAREX_E2E_PARENT_PID", std::process::id().to_string())
        .stdout(Stdio::from(log.try_clone().unwrap()))
        .stderr(Stdio::from(log));
    // macOS App Nap would slow an app other windows cover (see `Session::start`)
    #[cfg(target_os = "macos")]
    command.args(["-NSAppSleepDisabled", "YES"]);
    let mut child = command.spawn().unwrap();
    let deadline = Instant::now() + within;
    // Poll the log until the line shows up or the time is up
    let found = loop {
        // The line is in the process output or in a log file of the app's own `Logs` folder
        let logs = std::fs::read_dir(folder.join("Logs"))
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| std::fs::read_to_string(entry.path()).ok());
        // Any of the texts has the line
        if std::iter::once(std::fs::read_to_string(&log_path).unwrap_or_default())
            .chain(logs)
            .any(|text| text.contains(needle))
        {
            break true;
        }
        // Time is up
        if Instant::now() >= deadline {
            break false;
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    let _ = child.kill();
    let _ = child.wait();
    let _ = std::fs::remove_dir_all(&folder);
    found
}

/// Covers: [F-APP-01][FS-01-05][F-INT-01] the SilentRun setting keeps the main window closed at start-up like -silent does
/// Ported: `$TS` `startup.test.ts` "the SilentRun setting ... keep it closed while the tray icon is shown" and `app-service.ts`
/// `shouldShowMainWindow` = `!((silentFlag || silentRunSetting) && showTray)`. The tray icon is there in this launch.
#[test]
fn the_silent_run_setting_keeps_the_main_window_closed_at_start() {
    const HIDDEN: &str = "main window: silent start, hidden";
    // The `-silent` row is the control: it proves the log line is how a silent start shows itself
    for (args, config, label) in [
        (&["-silent"][..], r#"{"ShowTray": true}"#, "-silent"),
        (&[][..], r#"{"SilentRun": true, "ShowTray": true}"#, "SilentRun"),
    ] {
        assert!(
            log_has_line_after_start(args, config, HIDDEN, Duration::from_secs(30)),
            "{label}: the main window did not hide itself at start"
        );
    }
}

/// Covers: [FS-01-06][F-APP-11][F-INT-01][PS-09] without a tray icon a silent start still opens the main window
/// Ported: `$TS` `startup.test.ts` "without a tray icon the app is never invisible: every silent cause still shows the window".
/// Was red until fixed: the Rust start hid the window for `-silent` whenever the tray host existed, even with `ShowTray` off.
#[test]
fn silent_with_the_tray_icon_off_still_shows_the_main_window() {
    // 1. `-silent` on the command line, ShowTray off in the settings file of the launch
    let mut app = Session::start(&SessionOptions {
        args: vec!["-silent".to_owned()],
        seed: vec![(
            "ApplicationConfig.json".to_owned(),
            r#"{"ShowTray": false}"#.to_owned(),
        )],
        ..options()
    })
    .unwrap();
    // 2. The window is on screen (a hidden one would not even have settled for the control channel)
    when_idle(&mut app.client).unwrap();
    let state = app.client.call("window.state", json!({})).unwrap();
    assert_eq!(
        state["visible"], true,
        "the window was hidden with no tray icon to bring it back"
    );
    app.close();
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

// ---------------------------------------------------------------------------------------------------------------------
// R-05: `-AutoClose` (flow 01 §6 "-AutoClose and the task queue becomes idle | Exit()"; flow 07 §3)
// ---------------------------------------------------------------------------------------------------------------------

/// How long the mock host holds back its answer to an upload, so an app that leaves when the upload merely STARTS is caught.
const UPLOAD_DELAY: Duration = Duration::from_secs(3);
/// The route of the provider mock the custom file uploader posts to (`SHAREX_E2E_UPLOAD_SERVER` rewrites the host).
const FILE_ROUTE: &str = "POST /__host/uploads.example.test/file";
/// How long a "keeps running" case waits after the queue was idle, which is longer than any exit in the cases that end.
const KEEPS_RUNNING_FOR: Duration = Duration::from_secs(8);

/// The settings files that send a non-image file to the custom file uploader on the mock host.
fn auto_close_seed() -> Vec<(String, String)> {
    let uploader = serde_json::json!({
        "Version": "17.0.0", "Name": "Files", "DestinationType": "FileUploader",
        "RequestMethod": "POST", "RequestURL": "https://uploads.example.test/file",
        "Body": "MultipartFormData", "FileFormName": "file", "URL": "{json:link}"
    });
    vec![
        (
            "UploadersConfig.json".to_owned(),
            serde_json::json!({ "CustomUploadersList": [uploader], "CustomFileUploaderSelected": 0 })
                .to_string(),
        ),
        (
            "ApplicationConfig.json".to_owned(),
            serde_json::json!({ "DefaultTaskSettings": { "FileDestination": "CustomFileUploader" } })
                .to_string(),
        ),
    ]
}

/// A reply of the host that is slow to answer, so the upload is still going when it reaches the host.
fn slow(status: u16, body: &str) -> MockReply {
    MockReply {
        status,
        body: body.as_bytes().to_vec(),
        delay: Some(UPLOAD_DELAY),
        ..MockReply::default()
    }
}

/// The bodies of the uploads the mock host has received so far, as text (a file's bytes are in the multipart body).
fn uploaded_bodies(server: &MockServer) -> Vec<String> {
    server
        .received()
        .into_iter()
        .filter(|r| r.method == "POST")
        .map(|r| String::from_utf8_lossy(&r.body).into_owned())
        .collect()
}

/// Waits until the host has received `count` uploads and returns the moment the last one arrived.
fn wait_for_uploads(server: &MockServer, count: usize) -> Instant {
    wait_for(Duration::from_secs(30), "the uploads to reach the host", || {
        (uploaded_bodies(server).len() >= count).then(Instant::now)
    })
    .unwrap()
}

/// The app with the custom file uploader on the mock host, started with `-AutoClose` when asked and idle (no task yet). The
/// host's answer to uploads is scripted before any upload exists.
fn start_for_uploads(auto_close: bool, reply: MockReply) -> Session {
    // 1. The flag is the only launch argument: there is no file, so no task exists yet
    let mut app = Session::start(&SessionOptions {
        // The cases that must keep running pass no flag at all
        args: if auto_close {
            vec!["-AutoClose".into()]
        } else {
            Vec::new()
        },
        seed: auto_close_seed(),
        mock_providers: true,
        ..options()
    })
    .unwrap();
    // 2. Idle, then the host's answer is in place before the first upload
    when_idle(&mut app.client).unwrap();
    app.server.reply(FILE_ROUTE, reply);
    app
}

/// Starts the `FileUpload` job of a file `name` with `content` (written into the personal folder, not an image or a text file:
/// those go to other destinations); returns once the engine has handed the job over.
fn upload_file(app: &mut Session, name: &str, content: &str) {
    let file = app.personal_folder.join(name);
    std::fs::write(&file, content).unwrap();
    let out = sx_e2e_client::harness::trigger_job(
        &mut app.client,
        "jobs.run",
        serde_json::json!({ "job": "FileUpload", "file": file.to_string_lossy() }),
    )
    .unwrap();
    assert_eq!(out["status"], "dispatched", "{out}");
}

/// Covers: [F-APP-17][FS-07-04] with -AutoClose a file upload reaches the host, then the app ends with code 0
/// Ported: $TS app-lifecycle.test.ts "the app leaves by itself once the queue ... is idle" (the job is started over the control
/// channel: a file named on the command line is not uploaded at start-up, see the next test)
/// The host answers after 3 s: an app that leaves when the upload STARTS ends before the answer and fails the lower bound.
#[test]
fn auto_close_ends_the_app_with_code_zero_once_the_upload_is_done() {
    // 1. The app is idle and running, then one file is uploaded
    let mut app = start_for_uploads(true, slow(200, r#"{"link":"https://cdn.example.test/one"}"#));
    assert_eq!(
        app.wait_exit(Duration::ZERO),
        None,
        "the app ended before any task"
    );
    upload_file(&mut app, "one.bin", "AUTOCLOSE-ONE-PAYLOAD");
    // 2. The host received the file (its bytes are in the multipart body)
    let arrived = wait_for_uploads(&app.server, 1);
    assert!(
        uploaded_bodies(&app.server)[0].contains("AUTOCLOSE-ONE-PAYLOAD"),
        "the upload did not carry the file"
    );
    // 3. The app ends by itself with code 0, and not before the host's slow answer was due
    assert_eq!(app.wait_exit(Duration::from_secs(60)), Some(0), "exit code");
    let gap = arrived.elapsed();
    assert!(
        gap >= UPLOAD_DELAY - Duration::from_secs(1),
        "the app ended {gap:?} after the upload reached the host, before its answer was due"
    );
    // 4. Exactly one upload happened
    assert_eq!(uploaded_bodies(&app.server).len(), 1);
}

/// Covers: [F-APP-17][FS-07-04] two uploads in flight: the app ends only after the second has reached the host and finished
/// Ported: $TS app-lifecycle.test.ts "-AutoClose" (flow 07 §3: "the queue becomes idle", not "the first task ended")
#[test]
fn auto_close_with_two_uploads_ends_only_after_the_second_has_reached_the_host() {
    // 1. Two files, the second started while the first is still waiting for the host's slow answer
    let mut app = start_for_uploads(true, slow(200, r#"{"link":"https://cdn.example.test/x"}"#));
    upload_file(&mut app, "first.bin", "AUTOCLOSE-FIRST");
    upload_file(&mut app, "second.bin", "AUTOCLOSE-SECOND");
    // 2. Both uploads reach the host
    let last_arrival = wait_for_uploads(&app.server, 2);
    // 3. The app ends with code 0, and not before the answer to the later upload was due
    assert_eq!(app.wait_exit(Duration::from_secs(60)), Some(0), "exit code");
    let gap = last_arrival.elapsed();
    assert!(
        gap >= UPLOAD_DELAY - Duration::from_secs(1),
        "the app ended {gap:?} after the second upload reached the host, before its answer was due"
    );
    // 4. Each file was uploaded once
    let bodies = uploaded_bodies(&app.server);
    assert_eq!(bodies.len(), 2, "uploads: {}", bodies.len());
    assert_eq!(bodies.iter().filter(|b| b.contains("AUTOCLOSE-FIRST")).count(), 1);
    assert_eq!(
        bodies.iter().filter(|b| b.contains("AUTOCLOSE-SECOND")).count(),
        1
    );
}

/// Covers: [F-APP-17][FS-07-04] without -AutoClose the app keeps running after the same upload
/// Ported: $TS app-lifecycle.test.ts "-AutoClose" (the flag is what makes the app leave)
#[test]
fn without_auto_close_the_app_keeps_running_after_the_upload() {
    // 1. The same upload as the case that ends, no flag
    let mut app = start_for_uploads(false, slow(200, r#"{"link":"https://cdn.example.test/one"}"#));
    upload_file(&mut app, "one.bin", "NO-FLAG-PAYLOAD");
    // 2. The upload happened and the queue went idle (the point where -AutoClose leaves)
    wait_for_uploads(&app.server, 1);
    when_idle(&mut app.client).unwrap();
    // 3. Longer than any exit of the cases that end, the app is still running and still answers
    std::thread::sleep(KEEPS_RUNNING_FOR);
    assert_eq!(
        app.wait_exit(Duration::ZERO),
        None,
        "the app ended without -AutoClose"
    );
    when_idle(&mut app.client).unwrap();
    app.close();
}

/// Covers: [F-APP-17][FS-07-04] -AutoClose without a task keeps the app running: the queue never became idle after work
/// Ported: flow 07 §3 (`queueIdle` is raised when a task ends; with no task it never happens)
#[test]
fn auto_close_without_any_task_keeps_the_app_running() {
    // 1. The flag alone: no file, no job
    let mut app = start_for_uploads(true, slow(200, "{}"));
    // 2. Longer than any exit of the cases that end, the app is still running and still answers
    std::thread::sleep(KEEPS_RUNNING_FOR);
    assert_eq!(
        app.wait_exit(Duration::ZERO),
        None,
        "the app ended without a task"
    );
    when_idle(&mut app.client).unwrap();
    // 3. No upload was made
    assert!(uploaded_bodies(&app.server).is_empty());
    app.close();
}

/// Covers: [F-APP-17][FS-07-04] a failed upload still ends the app: the queue is idle whether or not the task succeeded
/// Ported: flow 07 §3 ("`finally`: ... if the queue is idle and -AutoClose, exit")
#[test]
fn auto_close_still_ends_the_app_when_the_upload_fails() {
    // 1. The host answers every upload with 500
    let mut app = start_for_uploads(true, slow(500, r#"{"error":"boom"}"#));
    upload_file(&mut app, "one.bin", "AUTOCLOSE-FAILING");
    // 2. The file reached the host
    let arrived = wait_for_uploads(&app.server, 1);
    assert!(uploaded_bodies(&app.server)[0].contains("AUTOCLOSE-FAILING"));
    // 3. The app ends with code 0 anyway, after the failing answer (a retry makes it later, never earlier)
    assert_eq!(app.wait_exit(Duration::from_secs(90)), Some(0), "exit code");
    let gap = arrived.elapsed();
    assert!(
        gap >= UPLOAD_DELAY - Duration::from_secs(1),
        "the app ended {gap:?} after the upload reached the host, before its answer was due"
    );
}

/// An app started without a control channel. The one case where it ENDS by itself on the command line needs this: a `Session`
/// waits for the control port, and an app that has already left by then is reported as a failed start instead of as the result.
struct HandApp {
    child: Child,
    folder: PathBuf,
    server: MockServer,
}

impl HandApp {
    /// Starts the app with `args`, the custom file uploader on a mock host that answers `reply` to every upload.
    fn start(args: &[String], reply: MockReply) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        // The host answers before the app starts: a started upload must find the script in place
        let server = MockServer::start().unwrap();
        server.reply(FILE_ROUTE, reply);
        let folder = std::env::temp_dir().join(format!(
            "sharex-auto-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir_all(&folder).unwrap();
        // The settings the scenario needs are on disk before the app reads them
        for (name, content) in auto_close_seed() {
            std::fs::write(folder.join(name), content).unwrap();
        }
        let log = std::fs::File::create(folder.join("app.log")).unwrap();
        let mut command = Command::new(env!("CARGO_BIN_EXE_sharex-desktop"));
        command
            .args(args)
            .arg("-multi")
            .env("SHAREX_PERSONAL_FOLDER", &folder)
            .env("SHAREX_DOCUMENTS_FOLDER", folder.join("Documents"))
            .env("SHAREX_E2E_SHELL_STUB", "1")
            .env("SHAREX_E2E_UPLOAD_SERVER", server.url())
            // The app ends itself if this test process dies without cleaning up
            .env("SHAREX_E2E_PARENT_PID", std::process::id().to_string())
            .stdout(Stdio::from(log.try_clone().unwrap()))
            .stderr(Stdio::from(log));
        // macOS App Nap would slow an app other windows cover (see `Session::start`)
        #[cfg(target_os = "macos")]
        command.args(["-NSAppSleepDisabled", "YES"]);
        Self {
            child: command.spawn().unwrap(),
            folder,
            server,
        }
    }

    /// Waits up to `within` for the app to end; its exit code, `None` while it still runs (or when a signal ended it).
    fn exit_code(&mut self, within: Duration) -> Option<i32> {
        let deadline = Instant::now() + within;
        // Poll until the process ended or the time is up
        loop {
            // Ended: the code
            if let Some(status) = self.child.try_wait().unwrap() {
                return status.code();
            }
            // Out of time: still running
            if Instant::now() > deadline {
                return None;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

impl Drop for HandApp {
    fn drop(&mut self) {
        // A run that is still going is stopped, then the scratch folder goes
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

/// A file in a scratch folder of its own; the folder is removed when this goes out of scope.
struct LaunchFile {
    folder: PathBuf,
    path: String,
}

impl LaunchFile {
    /// Writes `content` to `name` in a fresh scratch folder.
    fn new(name: &str, content: &str) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        // 1. A folder no other launch of this process or another one uses
        let folder = std::env::temp_dir().join(format!(
            "sharex-auto-in-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir_all(&folder).unwrap();
        // 2. The file inside it
        let file = folder.join(name);
        std::fs::write(&file, content).unwrap();
        Self {
            folder,
            path: file.to_string_lossy().into_owned(),
        }
    }
}

impl Drop for LaunchFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

/// Covers: [F-APP-17][FS-07-04] BUG (reproducing test): `-AutoClose` with a file named on the command line uploads it, then ends
/// Ported: $TS app-lifecycle.test.ts "the app leaves by itself once the queue of the file given on the command line is idle"
/// Fails today: the app does not run the launch arguments of its own start (only a forwarded second launch runs them, and then
/// only `-CustomUploader`), so no upload starts. See the report, BUGS.
#[test]
fn a_file_named_with_auto_close_on_the_command_line_is_uploaded_then_the_app_ends_with_code_zero() {
    // 1. The file is the first argument, `-AutoClose` follows
    let file = LaunchFile::new("cli.bin", "AUTOCLOSE-CLI-PAYLOAD");
    let mut app = HandApp::start(
        &[file.path.clone(), "-AutoClose".into()],
        slow(200, r#"{"link":"https://cdn.example.test/cli"}"#),
    );
    // 2. The host receives the file
    let arrived = wait_for_uploads(&app.server, 1);
    assert!(uploaded_bodies(&app.server)[0].contains("AUTOCLOSE-CLI-PAYLOAD"));
    // 3. The app ends by itself with code 0, not before the host's answer was due
    assert_eq!(app.exit_code(Duration::from_secs(60)), Some(0), "exit code");
    assert!(arrived.elapsed() >= UPLOAD_DELAY - Duration::from_secs(1));
}

/// Covers: [F-APP-17] BUG (reproducing test): a file named on the command line is uploaded when the app starts, with or without a flag
/// Ported: flow 01 §1 step 9.9 "Execute the initial command-line actions" and flow 18 §1 (a bare path uploads the file)
/// Fails today for the same reason as the test above; it isolates the launch argument from `-AutoClose`.
#[test]
fn a_file_named_on_the_command_line_is_uploaded_when_the_app_starts() {
    // 1. Only the file; the app keeps running, so a `Session` can watch it
    let file = LaunchFile::new("plain.bin", "CLI-PLAIN-PAYLOAD");
    let mut app = Session::start(&SessionOptions {
        args: vec![file.path.clone()],
        seed: auto_close_seed(),
        mock_providers: true,
        ..options()
    })
    .unwrap();
    // 2. The host receives the file
    wait_for_uploads(&app.server, 1);
    assert!(uploaded_bodies(&app.server)[0].contains("CLI-PLAIN-PAYLOAD"));
    app.close();
}

// ---------------------------------------------------------------------------------------------------------------------
// R-06: the personal folder. First match wins: sandbox, -portable, Portable file, PersonalPath policy, PersonalPath.cfg
// (beside the executable, else in the default folder), Documents/ShareX (flow 01 §2). `SHAREX_E2E_RESOLVE_FOLDER=1` makes the
// app run these rules although the harness names a folder; `SHAREX_E2E_DOCUMENTS` is its Documents folder,
// `SHAREX_E2E_EXE_DIR` the folder of its executable and `SHAREX_E2E_POLICIES` the policy source (the `$TS` hooks of the same
// names). Which folder an app uses is read from the disk: the history database is created in the personal folder at start.
// ---------------------------------------------------------------------------------------------------------------------

/// A scratch Documents folder and executable folder for one test, removed when it goes out of scope.
struct FolderTree {
    /// The folder that holds everything the test creates.
    root: PathBuf,
    /// What the app sees as Documents.
    documents: PathBuf,
    /// What the app sees as the folder of its executable.
    exe: PathBuf,
}

impl FolderTree {
    /// Creates the empty Documents and executable folders.
    fn new() -> Self {
        // A counter keeps the trees of parallel tests of this process apart
        static NEXT: AtomicU64 = AtomicU64::new(0);
        // The folder name carries the process id, so two test processes never share one
        let root = std::env::temp_dir().join(format!(
            "sharex-folders-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        ));
        // The two folders the app is told about
        let documents = root.join("docs");
        let exe = root.join("exe");
        // Both exist before the app starts, like the real Documents and executable folders
        std::fs::create_dir_all(&documents).unwrap();
        std::fs::create_dir_all(&exe).unwrap();
        Self { root, documents, exe }
    }

    /// `Documents/ShareX`, the folder of the last rule.
    fn default_folder(&self) -> PathBuf {
        self.documents.join("ShareX")
    }

    /// A folder of the tree that nothing has created yet.
    fn elsewhere(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }
}

impl Drop for FolderTree {
    fn drop(&mut self) {
        // The test is over: its folders go
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// Writes `text` into `path`, creating the folders above it.
fn write_file(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// Starts an app whose personal folder is chosen by the rules in `tree`.
fn launch_resolving(tree: &FolderTree, policies: Option<&Value>, args: &[&str]) -> Session {
    let documents = tree.documents.to_string_lossy().into_owned();
    let mut env = vec![
        ("SHAREX_E2E_RESOLVE_FOLDER".to_owned(), "1".to_owned()),
        ("SHAREX_E2E_DOCUMENTS".to_owned(), documents.clone()),
        // The harness names its own Documents folder; the same one must win in both switches
        ("SHAREX_DOCUMENTS_FOLDER".to_owned(), documents),
        (
            "SHAREX_E2E_EXE_DIR".to_owned(),
            tree.exe.to_string_lossy().into_owned(),
        ),
    ];
    // The policy source is only set when the case has a policy
    if let Some(policies) = policies {
        env.push(("SHAREX_E2E_POLICIES".to_owned(), policies.to_string()));
    }
    Session::start(&SessionOptions {
        args: args.iter().map(|a| (*a).to_owned()).collect(),
        env,
        ..options()
    })
    .unwrap()
}

/// Whether the app created its history database in `folder`: the mark of a personal folder that is in use.
fn in_use(folder: &Path) -> bool {
    folder.join("History.db").is_file()
}

/// Waits until `used` is the app's personal folder and checks that none of `others` is.
fn assert_personal_folder(app: &mut Session, used: &Path, others: &[&Path]) {
    // 1. The folder the rules name gets its database at start
    wait_for(
        Duration::from_secs(30),
        "the history database in the expected folder",
        || in_use(used).then_some(()),
    )
    .unwrap_or_else(|e| panic!("{e}: {used:?} holds {:?}", names_in(used)));
    // 2. The app has settled, so nothing is still being created
    when_idle(&mut app.client).unwrap();
    // 3. No other candidate was taken
    for other in others {
        assert!(
            !in_use(other),
            "the app used {other:?} although {used:?} wins: {:?}",
            names_in(other)
        );
    }
}

/// The names in a folder, for failure messages (empty when it does not exist).
fn names_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .map(|entries| {
            entries
                .flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

/// Covers: [FS-01-01][F-APP-05] row 1: `-sandbox` wins over every other rule and creates no folder and no file
/// Ported: $TS app-lifecycle.test.ts "[F-APP-05] default, PersonalPath.cfg, policy, Portable file and -portable pick the folder in that order of precedence" (sandbox row of flow 01 §2)
#[test]
fn personal_folder_sandbox_wins_over_every_other_rule_and_creates_nothing() {
    // 1. Every other rule has a folder to offer: -portable, a Portable file, a policy and both PersonalPath.cfg files
    let tree = FolderTree::new();
    let policy_target = tree.elsewhere("from-policy");
    let cfg_target = tree.elsewhere("from-cfg");
    write_file(&tree.exe.join("Portable"), "");
    write_file(&tree.exe.join("PersonalPath.cfg"), &cfg_target.to_string_lossy());
    write_file(
        &tree.default_folder().join("PersonalPath.cfg"),
        &cfg_target.to_string_lossy(),
    );
    let policies = json!({ "PersonalPath": policy_target.to_string_lossy() });
    // 2. The sandbox start
    let mut app = launch_resolving(&tree, Some(&policies), &["-sandbox", "-portable"]);
    when_idle(&mut app.client).unwrap();
    // 3. Nothing was created: no portable folder, no policy folder, no cfg folder, no database in the default folder
    assert!(!tree.exe.join("ShareX").exists(), "{:?}", names_in(&tree.exe));
    assert!(!policy_target.exists());
    assert!(!cfg_target.exists());
    assert_eq!(names_in(&tree.default_folder()), ["PersonalPath.cfg"]);
    // 4. The folder the harness handed over holds only its own log
    assert_eq!(names_in(&app.personal_folder), ["app.log"]);
    app.close();
}

/// Covers: [FS-01-01][F-APP-05] row 2: `-portable` uses `<exe>/ShareX` although a policy and both PersonalPath.cfg files name other folders
/// Ported: $TS app-lifecycle.test.ts "[F-APP-05] ..." (step 5, -portable alone gives <exe>/ShareX)
#[test]
fn personal_folder_portable_flag_uses_the_exe_folder_over_policy_and_cfg() {
    // 1. A policy and a PersonalPath.cfg beside the exe and in the default folder, no Portable file
    let tree = FolderTree::new();
    let policy_target = tree.elsewhere("from-policy");
    let cfg_target = tree.elsewhere("from-cfg");
    write_file(&tree.exe.join("PersonalPath.cfg"), &cfg_target.to_string_lossy());
    write_file(
        &tree.default_folder().join("PersonalPath.cfg"),
        &cfg_target.to_string_lossy(),
    );
    let policies = json!({ "PersonalPath": policy_target.to_string_lossy() });
    // 2. -portable picks <exe>/ShareX
    let mut app = launch_resolving(&tree, Some(&policies), &["-portable"]);
    assert_personal_folder(
        &mut app,
        &tree.exe.join("ShareX"),
        &[&policy_target, &cfg_target, &tree.default_folder()],
    );
    app.close();
}

/// Covers: [FS-01-01][F-APP-05] row 3: a file named Portable beside the executable uses `<exe>/ShareX` over a policy and the cfg files
/// Ported: $TS app-lifecycle.test.ts "[F-APP-05] ..." (step 4, a Portable file beats the policy)
#[test]
fn personal_folder_portable_file_uses_the_exe_folder_over_policy_and_cfg() {
    // 1. The Portable file, a policy and the cfg files; no -portable flag
    let tree = FolderTree::new();
    let policy_target = tree.elsewhere("from-policy");
    let cfg_target = tree.elsewhere("from-cfg");
    write_file(&tree.exe.join("Portable"), "");
    write_file(&tree.exe.join("PersonalPath.cfg"), &cfg_target.to_string_lossy());
    write_file(
        &tree.default_folder().join("PersonalPath.cfg"),
        &cfg_target.to_string_lossy(),
    );
    let policies = json!({ "PersonalPath": policy_target.to_string_lossy() });
    // 2. The Portable file picks <exe>/ShareX
    let mut app = launch_resolving(&tree, Some(&policies), &[]);
    assert_personal_folder(
        &mut app,
        &tree.exe.join("ShareX"),
        &[&policy_target, &cfg_target, &tree.default_folder()],
    );
    app.close();
}

/// Covers: [FS-01-01][F-APP-05] row 4: the PersonalPath policy beats both PersonalPath.cfg files
/// Ported: $TS app-lifecycle.test.ts "[F-APP-05] ..." (step 3, the policy beats PersonalPath.cfg)
#[test]
fn personal_folder_policy_beats_both_cfg_files() {
    // 1. A policy, a cfg beside the exe and a cfg in the default folder, each naming another folder
    let tree = FolderTree::new();
    let policy_target = tree.elsewhere("from-policy");
    let exe_cfg_target = tree.elsewhere("from-exe-cfg");
    let default_cfg_target = tree.elsewhere("from-default-cfg");
    write_file(
        &tree.exe.join("PersonalPath.cfg"),
        &exe_cfg_target.to_string_lossy(),
    );
    write_file(
        &tree.default_folder().join("PersonalPath.cfg"),
        &default_cfg_target.to_string_lossy(),
    );
    let policies = json!({ "PersonalPath": policy_target.to_string_lossy() });
    // 2. The policy's folder is used
    let mut app = launch_resolving(&tree, Some(&policies), &[]);
    assert_personal_folder(
        &mut app,
        &policy_target,
        &[
            &exe_cfg_target,
            &default_cfg_target,
            &tree.default_folder(),
            &tree.exe.join("ShareX"),
        ],
    );
    app.close();
}

/// Covers: [FS-01-01][F-APP-05] row 5: the PersonalPath.cfg beside the executable beats the one in the default folder
/// Ported: flow 01 §2 row 5 "next to the exe, else in the default personal folder"
#[test]
fn personal_folder_cfg_beside_the_exe_beats_the_cfg_in_the_default_folder() {
    // 1. Both files exist and name different folders
    let tree = FolderTree::new();
    let exe_cfg_target = tree.elsewhere("from-exe-cfg");
    let default_cfg_target = tree.elsewhere("from-default-cfg");
    write_file(
        &tree.exe.join("PersonalPath.cfg"),
        &exe_cfg_target.to_string_lossy(),
    );
    write_file(
        &tree.default_folder().join("PersonalPath.cfg"),
        &default_cfg_target.to_string_lossy(),
    );
    // 2. The one beside the executable names the folder in use
    let mut app = launch_resolving(&tree, None, &[]);
    assert_personal_folder(
        &mut app,
        &exe_cfg_target,
        &[&default_cfg_target, &tree.default_folder()],
    );
    app.close();
}

/// Covers: [FS-01-01][F-APP-05] row 5: with no cfg beside the executable, the PersonalPath.cfg in the default folder names the folder
/// Ported: $TS app-lifecycle.test.ts "[F-APP-05] ..." (step 2, PersonalPath.cfg in the default folder)
#[test]
fn personal_folder_cfg_in_the_default_folder_names_the_folder() {
    // 1. Only the default folder has a cfg
    let tree = FolderTree::new();
    let target = tree.elsewhere("from-cfg");
    write_file(
        &tree.default_folder().join("PersonalPath.cfg"),
        &target.to_string_lossy(),
    );
    // 2. Its folder is used, and the default folder (which only holds the cfg) is not
    let mut app = launch_resolving(&tree, None, &[]);
    assert_personal_folder(&mut app, &target, &[&tree.default_folder()]);
    app.close();
}

/// Covers: [FS-01-01][F-APP-05] row 6: with no other rule, the personal folder is `Documents/ShareX`
/// Ported: $TS app-lifecycle.test.ts "[F-APP-05] ..." (step 1, default)
#[test]
fn personal_folder_default_is_documents_sharex() {
    // 1. No cfg, no policy, no flag
    let tree = FolderTree::new();
    // 2. Documents/ShareX is created and used, not the executable's folder
    let mut app = launch_resolving(&tree, None, &[]);
    assert_personal_folder(&mut app, &tree.default_folder(), &[&tree.exe.join("ShareX")]);
    app.close();
}

/// Covers: [FS-01-01][F-APP-05] folder variables in PersonalPath.cfg are expanded: `%MyDocuments%` is the Documents folder
/// Ported: flow 01 §2 "Folder variables are expanded (FileHelpers.ExpandFolderVariables, e.g. %MyDocuments%)"
#[test]
fn personal_folder_cfg_expands_the_mydocuments_variable() {
    // 1. The cfg names a folder below %MyDocuments%
    let tree = FolderTree::new();
    write_file(
        &tree.default_folder().join("PersonalPath.cfg"),
        "%MyDocuments%/expanded-folder",
    );
    // 2. The folder below the (test) Documents folder is used; no folder with the literal variable name appears
    let mut app = launch_resolving(&tree, None, &[]);
    assert_personal_folder(
        &mut app,
        &tree.documents.join("expanded-folder"),
        &[&tree.default_folder()],
    );
    assert!(!tree.documents.join("%MyDocuments%").exists());
    assert!(!tree.exe.join("%MyDocuments%").exists());
    app.close();
}

/// Covers: [FS-01-01][F-APP-05] a relative path in PersonalPath.cfg is resolved against the executable's folder
/// Ported: flow 01 §2 row 5 "relative paths resolved against the exe dir"
#[test]
fn personal_folder_relative_cfg_path_resolves_against_the_exe_folder() {
    // 1. The cfg sits in the default folder (not beside the exe) and names a relative folder
    let tree = FolderTree::new();
    write_file(&tree.default_folder().join("PersonalPath.cfg"), "relative/target");
    // 2. The folder is below the executable's folder, not below the cfg's folder
    let mut app = launch_resolving(&tree, None, &[]);
    assert_personal_folder(
        &mut app,
        &tree.exe.join("relative").join("target"),
        &[&tree.default_folder().join("relative").join("target")],
    );
    app.close();
}

/// Covers: [FS-01-01][F-APP-05] an empty PersonalPath.cfg is ignored: the next rule decides
/// Ported: flow 01 §2 row 5 and R2-04 "empty files skipped"
#[test]
fn personal_folder_empty_cfg_is_ignored() {
    // 1. An empty cfg beside the exe, and a cfg in the default folder that names a folder
    let tree = FolderTree::new();
    let target = tree.elsewhere("from-default-cfg");
    write_file(&tree.exe.join("PersonalPath.cfg"), "");
    write_file(
        &tree.default_folder().join("PersonalPath.cfg"),
        &target.to_string_lossy(),
    );
    // 2. The empty file is skipped and the second one is read
    let mut app = launch_resolving(&tree, None, &[]);
    assert_personal_folder(
        &mut app,
        &target,
        &[&tree.default_folder(), &tree.exe.join("ShareX")],
    );
    app.close();
    // 3. With the second cfg gone, only the empty file is left: the default folder is used
    let alone = FolderTree::new();
    write_file(&alone.exe.join("PersonalPath.cfg"), "  \n");
    let mut app = launch_resolving(&alone, None, &[]);
    assert_personal_folder(&mut app, &alone.default_folder(), &[&alone.exe.join("ShareX")]);
    app.close();
}

/// Covers: [FS-01-01][F-APP-05] a folder that cannot be created: the default is used and an error dialog names the path and the method; the logs hold no path
/// Ported: flow 01 §2 "If the folder cannot be created, a message shows the path and the detection method, and the default is used"
#[test]
fn personal_folder_that_cannot_be_created_falls_back_to_the_default_with_a_notice() {
    // 1. The cfg names a folder below a plain file: it cannot be created
    let tree = FolderTree::new();
    let blocker = tree.elsewhere("blocker");
    write_file(&blocker, "not a folder");
    let unusable = blocker.join("sub");
    write_file(
        &tree.default_folder().join("PersonalPath.cfg"),
        &unusable.to_string_lossy(),
    );
    // 2. The default folder is used instead
    let mut app = launch_resolving(&tree, None, &[]);
    assert_personal_folder(&mut app, &tree.default_folder(), &[&tree.exe.join("ShareX")]);
    // 3. The notice is an error dialog with the path, the detection method and the folder used instead
    let dialog = wait_for_dialog(&mut app.client, "dialog", "s-com-01-message").unwrap();
    assert_eq!(text_of(&dialog, "s-com-01").as_deref(), Some("ShareX - Error"));
    let message = text_of(&dialog, "s-com-01-message").unwrap_or_default();
    assert!(
        message.contains(&format!("Unable to create folder \"{}\"", unusable.display())),
        "{message}"
    );
    assert!(
        message.contains("Personal path detection method: PersonalPath.cfg file"),
        "{message}"
    );
    assert!(
        message.contains(&format!(
            "The default personal folder is used instead: {}",
            tree.default_folder().display()
        )),
        "{message}"
    );
    // 4. No log holds a path of the test (CLAUDE.md rule 3): the app's own log lines and the log files of the folder
    let mut logs = vec![std::fs::read_to_string(app.personal_folder.join("app.log")).unwrap_or_default()];
    // Every file of the Logs folder is one more log
    for file in std::fs::read_dir(tree.default_folder().join("Logs"))
        .unwrap()
        .flatten()
    {
        logs.push(std::fs::read_to_string(file.path()).unwrap_or_default());
    }
    // None of them may contain the folder the test made
    for log in &logs {
        assert!(
            !log.contains(&*tree.root.to_string_lossy()),
            "a log holds a path: {log}"
        );
    }
    app.close();
}

/// Opens the Paths page of the settings window and returns its tree.
fn open_paths_page(app: &mut Session) -> Value {
    when_idle(&mut app.client).unwrap();
    // The tray row opens the settings window
    app.client
        .call("tray.pick", json!({ "id": "window:application-settings" }))
        .unwrap();
    wait_for(Duration::from_secs(10), "the settings window", || {
        app.client
            .inspect("settings")
            .ok()
            .filter(|t| !texts_in(t).is_empty())
    })
    .unwrap();
    when_idle(&mut app.client).unwrap();
    // The page is chosen by the text of its navigation entry
    app.client
        .call("ui.clickText", json!({ "text": "Paths", "viewport": "settings" }))
        .unwrap();
    wait_for(Duration::from_secs(10), "the Paths page", || {
        let tree = app.client.inspect("settings").ok()?;
        text_of(&tree, "s-personal-folder-path").map(|_| tree)
    })
    .unwrap()
}

/// The personal folder the Paths page shows.
fn shown_personal_folder(app: &mut Session) -> String {
    let tree = open_paths_page(app);
    // The box of the personal folder holds the folder in use (the preview line under it reads "Preview: <folder>")
    text_of(&tree, "s-personal-folder-path").unwrap()
}

/// Presses Browse of the Paths page, which opens the "Change the personal folder" dialog.
fn open_folder_dialog(app: &mut Session) {
    app.client
        .call(
            "ui.clickId",
            json!({ "id": "s-personal-folder-browse", "viewport": "settings" }),
        )
        .unwrap();
    wait_for_dialog(&mut app.client, "backup-dialog", "s-backup-choose").unwrap();
}

/// Waits until the folder dialog shows one of `outcomes` and returns the one it shows.
fn folder_dialog_outcome(app: &mut Session, outcomes: &[&str]) -> Result<String, String> {
    wait_for(
        Duration::from_secs(10),
        "the outcome of the folder change",
        || {
            let texts = texts_in(&app.client.inspect("backup-dialog").ok()?);
            outcomes
                .iter()
                .find(|o| texts.iter().any(|t| t == **o))
                .map(|o| (*o).to_owned())
        },
    )
}

/// Stores `folder` as the personal folder the way the dialog's run command does (`settings.backup.run` with the chosen path).
fn store_personal_folder(app: &mut Session, folder: &Path) -> Result<String, String> {
    open_paths_page(app);
    open_folder_dialog(app);
    trigger_job(
        &mut app.client,
        "settings.backup.run",
        json!({ "path": folder.to_string_lossy() }),
    )?;
    folder_dialog_outcome(
        app,
        &[
            "Restart ShareX to apply the change.",
            "The personal folder could not be stored.",
        ],
    )
}

/// Every `PersonalPath.cfg` below `root`.
fn cfg_files_below(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    // Walk the folder tree
    while let Some(dir) = pending.pop() {
        // Each entry is a folder to walk or a file to test
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let path = entry.path();
            // Folders are walked, the cfg files are collected
            if path.is_dir() {
                pending.push(path);
            } else if path.file_name().is_some_and(|n| n == "PersonalPath.cfg") {
                found.push(path);
            }
        }
    }
    found
}

/// Covers: [FS-01-01][F-APP-05][F-SET-14] round trip: the folder changed in Settings is the folder after a restart, and changing it back works
/// Ported: card R-06 "round trip: change the folder in the settings, restart -> the new folder is used; after that change it back -> works"
#[test]
fn personal_folder_changed_in_settings_is_used_after_a_restart_and_changing_it_back_works() {
    let tree = FolderTree::new();
    let new_folder = tree.elsewhere("moved");
    // 1. First start: the default folder; the Paths page shows it
    let mut first = launch_resolving(&tree, None, &[]);
    assert_personal_folder(&mut first, &tree.default_folder(), &[&new_folder]);
    assert_eq!(
        shown_personal_folder(&mut first),
        tree.default_folder().to_string_lossy()
    );
    // 2. The folder is changed: the dialog says Restart
    let outcome = store_personal_folder(&mut first, &new_folder).unwrap();
    assert_eq!(outcome, "Restart ShareX to apply the change.");
    first.close();
    // 3. The restart uses the new folder, and the Paths page shows it
    let mut second = launch_resolving(&tree, None, &[]);
    assert_personal_folder(&mut second, &new_folder, &[]);
    assert_eq!(shown_personal_folder(&mut second), new_folder.to_string_lossy());
    // 4. Changing it back to the default folder works from the moved folder (the cfg is stored where the next start reads it)
    let outcome = store_personal_folder(&mut second, &tree.default_folder()).unwrap();
    assert_eq!(outcome, "Restart ShareX to apply the change.");
    second.close();
    // 5. Forget what the first start created, so the third start has to create it again
    std::fs::remove_file(tree.default_folder().join("History.db")).unwrap();
    let mut third = launch_resolving(&tree, None, &[]);
    assert_personal_folder(&mut third, &tree.default_folder(), &[]);
    assert_eq!(
        shown_personal_folder(&mut third),
        tree.default_folder().to_string_lossy()
    );
    third.close();
}

/// Covers: [UI-S-04-13] the Open… buttons of the Paths page (old window, `$TS folder-editors.tsx`) hand the folders to the OS: the personal folder's one the
/// folder in use, the screenshots folder's one the screenshots folder (`Screenshots` below the personal folder). The launcher is the e2e recorder, so no
/// file manager opens on the developer's machine.
#[test]
fn the_open_buttons_of_the_paths_page_open_the_personal_and_the_screenshots_folder() {
    let tree = FolderTree::new();
    let mut app = launch_resolving(&tree, None, &[]);
    open_paths_page(&mut app);
    // 1. The personal folder's Open… opens the folder the page shows
    app.client
        .call(
            "ui.clickId",
            json!({ "id": "s-personal-folder-open", "viewport": "settings" }),
        )
        .unwrap();
    let personal = tree.default_folder().to_string_lossy().into_owned();
    wait_for(
        Duration::from_secs(10),
        "the launch of the personal folder",
        || {
            let log = app.client.call("platform.fake.shell.log", json!({})).ok()?;
            log.to_string().contains(&personal).then_some(log)
        },
    )
    .unwrap();
    // 2. The screenshots folder's Open… runs the job that opens the screenshots folder
    app.client
        .call(
            "ui.clickId",
            json!({ "id": "s-screenshots-folder-open", "viewport": "settings" }),
        )
        .unwrap();
    let screenshots = tree
        .default_folder()
        .join("Screenshots")
        .to_string_lossy()
        .into_owned();
    let log = wait_for(
        Duration::from_secs(10),
        "the launch of the screenshots folder",
        || {
            let log = app.client.call("platform.fake.shell.log", json!({})).ok()?;
            log.to_string().contains(&screenshots).then_some(log)
        },
    )
    .unwrap();
    // Both launches are paths, in the order of the presses
    assert_eq!(
        log.as_array()
            .unwrap()
            .iter()
            .map(|c| c["kind"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["path", "path"],
        "{log}"
    );
    app.close();
}

/// Covers: [F-APP-06][F-SET-14] choosing a folder in the "Change the personal folder" dialog stores it and says to restart
/// Ported: $TS cov-c-backup.test.ts "choosing a folder says to restart ..." (Paths page > Browse > folder dialog)
/// BUG (reproducing test): fails today, the answered folder dialog changes nothing. See the report.
#[test]
fn personal_folder_chosen_in_the_folder_dialog_is_stored_and_the_dialog_says_to_restart() {
    let tree = FolderTree::new();
    let chosen = tree.elsewhere("chosen");
    std::fs::create_dir_all(&chosen).unwrap();
    // 1. The Paths page's Browse opens the dialog; the next folder dialog answers with the folder
    let mut app = launch_resolving(&tree, None, &[]);
    open_paths_page(&mut app);
    open_folder_dialog(&mut app);
    answer_dialog(&mut app.client, "folder", Some(&chosen)).unwrap();
    // 2. Choose a folder... asks for it
    app.client
        .call(
            "ui.clickId",
            json!({ "id": "s-backup-choose", "viewport": "backup-dialog" }),
        )
        .unwrap();
    // 3. The folder dialog was asked for, so the click reached the app
    wait_for(Duration::from_secs(10), "the folder dialog to be asked", || {
        let shown = app.client.call("platform.fake.dialogs.shown", json!({})).ok()?;
        (shown.as_array()?.len() == 1).then_some(())
    })
    .unwrap();
    // 4. The dialog says to restart, and a PersonalPath.cfg with the folder exists where the next start reads it
    let outcome = folder_dialog_outcome(
        &mut app,
        &[
            "Restart ShareX to apply the change.",
            "The personal folder could not be stored.",
        ],
    );
    assert_eq!(outcome.as_deref(), Ok("Restart ShareX to apply the change."));
    let stored: Vec<String> = cfg_files_below(&tree.root)
        .iter()
        .map(|f| std::fs::read_to_string(f).unwrap())
        .collect();
    assert_eq!(stored, [chosen.to_string_lossy().into_owned()]);
    app.close();
}

/// Presses Browse and runs the change to `target`, then checks that it was refused and that no cfg was written anywhere.
fn assert_change_is_refused(app: &mut Session, tree: &FolderTree) {
    let target = tree.elsewhere("refused-target");
    // 1. The change is asked for
    let outcome = store_personal_folder(app, &target).unwrap();
    // 2. The dialog gives the reason, no cfg file was written and the target folder was not made
    assert_eq!(outcome, "The personal folder could not be stored.");
    assert_eq!(cfg_files_below(&tree.root), Vec::<PathBuf>::new());
    assert!(!target.exists());
}

/// Covers: [FS-01-01][F-SET-14] with `-portable` the folder cannot be changed in Settings
/// Ported: flow 01 §2 "Settings UI can change PersonalPath.cfg" together with the portable rows (the cfg is not read there)
#[test]
fn personal_folder_change_is_refused_with_the_portable_flag() {
    // 1. The app starts in the executable's folder
    let tree = FolderTree::new();
    let mut app = launch_resolving(&tree, None, &["-portable"]);
    assert_personal_folder(&mut app, &tree.exe.join("ShareX"), &[&tree.default_folder()]);
    // 2. A change of the folder is refused
    assert_change_is_refused(&mut app, &tree);
    app.close();
}

/// Covers: [FS-01-01][F-SET-14] with a Portable file the folder cannot be changed in Settings
/// Ported: flow 01 §2 row 3 (Portable is true: the cfg is not read)
#[test]
fn personal_folder_change_is_refused_with_a_portable_file() {
    // 1. The Portable file puts the app in the executable's folder
    let tree = FolderTree::new();
    write_file(&tree.exe.join("Portable"), "");
    let mut app = launch_resolving(&tree, None, &[]);
    assert_personal_folder(&mut app, &tree.exe.join("ShareX"), &[&tree.default_folder()]);
    // 2. A change of the folder is refused
    assert_change_is_refused(&mut app, &tree);
    app.close();
}

/// Covers: [FS-01-01][F-SET-14] with the PersonalPath policy the folder cannot be changed in Settings
/// Ported: flow 01 §2 row 4 (a policy is stronger than the user's file)
#[test]
fn personal_folder_change_is_refused_with_the_personal_path_policy() {
    // 1. The policy names the folder in use
    let tree = FolderTree::new();
    let policy_target = tree.elsewhere("from-policy");
    let policies = json!({ "PersonalPath": policy_target.to_string_lossy() });
    let mut app = launch_resolving(&tree, Some(&policies), &[]);
    assert_personal_folder(&mut app, &policy_target, &[&tree.default_folder()]);
    // 2. A change of the folder is refused
    assert_change_is_refused(&mut app, &tree);
    app.close();
}

/// Covers: [FS-01-01][FS-01-02][F-SET-14] with `-sandbox` the folder cannot be changed in Settings and nothing is written
/// Ported: flow 01 §2 row 1 (sandbox has no files at all)
#[test]
fn personal_folder_change_is_refused_in_the_sandbox() {
    let tree = FolderTree::new();
    let mut app = launch_resolving(&tree, None, &["-sandbox"]);
    assert_change_is_refused(&mut app, &tree);
    // The sandbox still created no folder in Documents or beside the executable
    assert!(!tree.default_folder().exists());
    assert!(!tree.exe.join("ShareX").exists());
    app.close();
}

/// Covers: [FS-01-01] the harness's own folder (`SHAREX_PERSONAL_FOLDER`) alone is used as before: the rules do not run without `SHAREX_E2E_RESOLVE_FOLDER`
/// Ported: card R-06 "Existing e2e behaviour with SHAREX_PERSONAL_FOLDER alone is unchanged"
#[test]
fn personal_folder_named_by_the_environment_alone_is_still_used_over_every_rule() {
    // 1. A Portable file, a policy and a cfg that would each win under the rules
    let tree = FolderTree::new();
    let policy_target = tree.elsewhere("from-policy");
    write_file(&tree.exe.join("Portable"), "");
    write_file(
        &tree.default_folder().join("PersonalPath.cfg"),
        &tree.elsewhere("from-cfg").to_string_lossy(),
    );
    let mut app = Session::start(&SessionOptions {
        env: vec![
            (
                "SHAREX_E2E_DOCUMENTS".to_owned(),
                tree.documents.to_string_lossy().into_owned(),
            ),
            (
                "SHAREX_E2E_EXE_DIR".to_owned(),
                tree.exe.to_string_lossy().into_owned(),
            ),
            (
                "SHAREX_E2E_POLICIES".to_owned(),
                json!({ "PersonalPath": policy_target.to_string_lossy() }).to_string(),
            ),
        ],
        ..options()
    })
    .unwrap();
    // 2. The folder the harness named is the one in use, and no rule's folder was taken
    let harness_folder = app.personal_folder.clone();
    assert_personal_folder(
        &mut app,
        &harness_folder,
        &[
            &tree.exe.join("ShareX"),
            &policy_target,
            &tree.elsewhere("from-cfg"),
        ],
    );
    app.close();
}

// ---------------------------------------------------------------------------------------------------------------------
// R-07: the remembered main window bounds (flow 01 §7, flow 19: defaults 900 x 720, minimum width 760; Q4: a saved position
// on a display that is gone is dropped and the default position is used). `RememberMainFormSize` and
// `RememberMainFormPosition` choose what is restored; `MainFormSize` {Width, Height} and `MainFormPosition` {X, Y} hold it.
// The size is read from `ui.screenshot` (the main viewport's logical size); the position is read from the OS window list of the app's
// process on macOS and from what X11 tells the window on Linux. On Windows the cases do not run.
// ---------------------------------------------------------------------------------------------------------------------

/// The logical size of the main window, from its screenshot.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn main_size(app: &mut Session) -> (u64, u64) {
    let shot = app
        .client
        .call("ui.screenshot", json!({ "viewport": "main" }))
        .unwrap();
    (shot["width"].as_u64().unwrap(), shot["height"].as_u64().unwrap())
}

/// Starts an app whose personal folder holds `config` as `ApplicationConfig.json` and waits until it is idle.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn launch_with_config(config: &str) -> Session {
    let mut app = Session::start(&SessionOptions {
        seed: vec![("ApplicationConfig.json".to_owned(), config.to_owned())],
        ..options()
    })
    .unwrap();
    when_idle(&mut app.client).unwrap();
    app
}

/// JavaScript for Automation: prints `name|x|y|width|height|onscreen` for every window of the process whose id is the argument.
#[cfg(target_os = "macos")]
const WINDOW_LIST_SCRIPT: &str = r#"
ObjC.import("CoreGraphics");
function run(argv) {
  var pid = parseInt(argv[0]);
  var windows = ObjC.castRefToObject($.CGWindowListCopyWindowInfo($.kCGWindowListOptionAll, $.kCGNullWindowID));
  var out = [];
  for (var i = 0; i < windows.count; i++) {
    var w = ObjC.deepUnwrap(windows.objectAtIndex(i));
    if (w.kCGWindowOwnerPID === pid) {
      var b = w.kCGWindowBounds;
      out.push([w.kCGWindowName || "", b.X, b.Y, b.Width, b.Height, w.kCGWindowIsOnscreen ? 1 : 0].join("|"));
    }
  }
  return out.join("\n");
}
"#;

/// The top left corner (x, y) in points of the on-screen window titled `ShareX` of the app, from the OS window list.
#[cfg(target_os = "macos")]
fn main_position(app: &mut Session) -> (i64, i64) {
    let out = Command::new("osascript")
        .args([
            "-l",
            "JavaScript",
            "-e",
            WINDOW_LIST_SCRIPT,
            &app.pid().to_string(),
        ])
        .output()
        .unwrap();
    let listing = String::from_utf8_lossy(&out.stdout).into_owned();
    // The line of the main window: titled ShareX and on screen
    let line = listing
        .lines()
        .find(|l| l.starts_with("ShareX|") && l.ends_with("|1"))
        .unwrap_or_else(|| {
            panic!(
                "no on-screen ShareX window in {listing:?} {}",
                String::from_utf8_lossy(&out.stderr)
            )
        });
    let parts: Vec<&str> = line.split('|').collect();
    (parts[1].parse().unwrap(), parts[2].parse().unwrap())
}

/// The top left corner (x, y) of the main window with its frame, as X11 tells it. The window manager puts the frame around the window
/// after it is shown, so the place counts once it has held still for a second.
#[cfg(target_os = "linux")]
fn main_position(app: &mut Session) -> (i64, i64) {
    let mut last = (0, 0);
    let mut still = 0;
    // Ten looks per second, for ten seconds at most
    for _ in 0..100 {
        let state = app
            .client
            .call("window.state", json!({ "viewport": "main" }))
            .unwrap();
        let place = (
            state["x"].as_f64().unwrap_or(-1.0).round() as i64,
            state["y"].as_f64().unwrap_or(-1.0).round() as i64,
        );
        // A move starts the count again
        still = if place == last { still + 1 } else { 0 };
        last = place;
        // One second without a change
        if still == 10 {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    last
}

/// The window position of an app started with no settings at all: where the OS puts a new window.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn default_position() -> (i64, i64) {
    let mut app = launch_with_config("{}");
    let position = main_position(&mut app);
    app.close();
    position
}

/// Asserts that two window positions are the same place. The OS converts the window frame between floating point and whole
/// points, so a position can come back one point off (seen: 119 for 120 and 829 for 830); two points are allowed.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn assert_same_place(actual: (i64, i64), expected: (i64, i64), what: &str) {
    assert!(
        (actual.0 - expected.0).abs() <= 2 && (actual.1 - expected.1).abs() <= 2,
        "{what}: the window is at {actual:?}, expected {expected:?} (two points of rounding allowed)"
    );
}

/// How long the window is left alone after the app answers. A resize in the first moments of the app's life is not
/// remembered (found by hand: a resize right after the control channel is up is never written, the same resize two
/// seconds later is), so the tests let the start-up finish before they resize.
#[cfg(any(target_os = "macos", target_os = "linux"))]
const STARTUP_GRACE: Duration = Duration::from_secs(3);

/// How long the tests watch the settings file after a resize. The save was seen within two seconds of the last resize.
#[cfg(any(target_os = "macos", target_os = "linux"))]
const SAVE_WATCH: Duration = Duration::from_secs(6);

/// Resizes the window through the app in `steps` (one control call each, like a drag, with the app drawing its frames after each
/// step) and watches `ApplicationConfig.json` while doing so and for `SAVE_WATCH` after. Returns the number of distinct writes
/// seen (by modification time) and the file's text at the end. The engine only runs its pending work (the save of the settled
/// bounds) when something drives it, so the watch calls `app.settle` in every round, as the other flows of this suite do.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn drag_and_watch(app: &mut Session, steps: &[(f64, f64)]) -> (usize, String) {
    let file = app.personal_folder.join("ApplicationConfig.json");
    // 1. The start-up is over and the file is as the app left it
    std::thread::sleep(STARTUP_GRACE);
    when_idle(&mut app.client).unwrap();
    let baseline = std::fs::metadata(&file).unwrap().modified().unwrap();
    let mut writes = std::collections::BTreeSet::new();
    // 2. The drag: one resize per step, each followed by the frames the app draws at that size
    for (width, height) in steps {
        app.client
            .call("ui.resize", json!({ "width": width, "height": height }))
            .unwrap();
        app.client.settle(Duration::from_secs(5)).unwrap();
        let modified = std::fs::metadata(&file).unwrap().modified().unwrap();
        // A file newer than the baseline was written by the resize
        if modified != baseline {
            writes.insert(modified);
        }
    }
    // 3. Watch the file after the drag; every distinct modification time after the baseline is one write
    let until = Instant::now() + SAVE_WATCH;
    // Poll fast enough to see each write
    while Instant::now() < until {
        app.client.settle(Duration::from_secs(5)).unwrap();
        let modified = std::fs::metadata(&file).unwrap().modified().unwrap();
        // The same test as in the drag: a newer file is a write
        if modified != baseline {
            writes.insert(modified);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    (writes.len(), std::fs::read_to_string(&file).unwrap())
}

/// Covers: [F-APP-12][FS-01-07] with both remember settings on, the window opens at the saved size and position
/// Ported: card R-07 "size on ... restart -> 1000x800" and flow 01 §7
#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn main_window_opens_at_the_saved_size_and_position() {
    // 1. Both settings on, 1000 x 800 at (120, 140)
    let mut app = launch_with_config(
        r#"{"RememberMainFormSize":true,"RememberMainFormPosition":true,"MainFormSize":{"Width":1000,"Height":800},"MainFormPosition":{"X":120,"Y":140}}"#,
    );
    // 2. The window has that size and that place
    assert_eq!(main_size(&mut app), (1000, 800));
    assert_same_place(main_position(&mut app), (120, 140), "saved position");
    app.close();
}

/// Covers: [F-APP-12][FS-01-07] with both settings off the saved bounds are ignored (900 x 720, default place) and a resize writes nothing
/// Ported: card R-07 "both off -> 900x720 and nothing written"
#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn main_window_ignores_saved_bounds_when_both_remember_settings_are_off_and_writes_nothing() {
    let default_place = default_position();
    // 1. Both off, with bounds that would be visible if they were used
    let seed = r#"{"RememberMainFormSize":false,"RememberMainFormPosition":false,"MainFormSize":{"Width":1000,"Height":800},"MainFormPosition":{"X":120,"Y":140}}"#;
    let mut app = launch_with_config(seed);
    // 2. The default size and the default place
    assert_eq!(main_size(&mut app), (900, 720));
    assert_same_place(main_position(&mut app), default_place, "both settings off");
    // 3. A resize through the app is not written: the file is byte for byte the seed after the watch
    let (writes, text) = drag_and_watch(&mut app, &[(960.0, 760.0), (1000.0, 800.0)]);
    assert_eq!(writes, 0, "the file was written although both settings are off");
    assert_eq!(text, seed);
    app.close();
    // 4. Positive control: the same drag with the size setting on is written, so the silence above is the setting's doing
    let mut control = launch_with_config(r#"{"RememberMainFormSize":true}"#);
    let (writes, _) = drag_and_watch(&mut control, &[(960.0, 760.0), (1000.0, 800.0)]);
    assert_eq!(writes, 1, "the control drag was not written exactly once");
    control.close();
}

/// Covers: [F-APP-12][FS-01-07] only the position on: the window is placed but keeps the default size
/// Ported: card R-07 "only position on -> size stays the default"
#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn main_window_with_only_the_position_remembered_keeps_the_default_size() {
    // 1. Position on, size off, a saved size that must not be used
    let mut app = launch_with_config(
        r#"{"RememberMainFormSize":false,"RememberMainFormPosition":true,"MainFormSize":{"Width":1000,"Height":800},"MainFormPosition":{"X":120,"Y":140}}"#,
    );
    // 2. 900 x 720 at the saved place
    assert_eq!(main_size(&mut app), (900, 720));
    assert_same_place(main_position(&mut app), (120, 140), "saved position");
    app.close();
}

/// Covers: [F-APP-12][FS-01-07] only the size on: the window has the saved size and not the saved position
/// Ported: card R-07 "size on" (the mirror of the position-only case)
#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn main_window_with_only_the_size_remembered_does_not_use_the_saved_position() {
    // 1. Size on, position off, a saved position that must not be used
    let mut app = launch_with_config(
        r#"{"RememberMainFormSize":true,"RememberMainFormPosition":false,"MainFormSize":{"Width":1000,"Height":800},"MainFormPosition":{"X":120,"Y":140}}"#,
    );
    // 2. 1000 x 800, and a place that is not the saved one
    assert_eq!(main_size(&mut app), (1000, 800));
    let place = main_position(&mut app);
    assert!(
        (place.0 - 120).abs() > 2 || (place.1 - 140).abs() > 2,
        "the window is at the saved position {place:?}"
    );
    app.close();
}

/// Covers: [F-APP-12][FS-01-07] a saved width below the minimum is raised to 760
/// Ported: card R-07 "saved width 300 -> 760" and flow 19 "minimum width 760"
#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn main_window_saved_width_below_the_minimum_is_raised_to_760() {
    // 1. A saved width of 300
    let mut app =
        launch_with_config(r#"{"RememberMainFormSize":true,"MainFormSize":{"Width":300,"Height":800}}"#);
    // 2. The window is 760 wide and keeps the saved height
    assert_eq!(main_size(&mut app), (760, 800));
    app.close();
}

/// Covers: [F-APP-12][FS-01-07] broken settings (a file that is not JSON, values of the wrong type) give the defaults and no crash
/// Ported: card R-07 "broken values in the JSON -> defaults"
#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn main_window_broken_settings_give_the_default_bounds_and_the_app_runs() {
    let default_place = default_position();
    // 1. Two kinds of damage: the file is not JSON; the file is JSON with values of the wrong type
    for (kind, config) in [
        ("not json", "{ broken"),
        (
            "wrong types",
            r#"{"RememberMainFormSize":true,"RememberMainFormPosition":true,"MainFormSize":"big","MainFormPosition":{"X":"a"}}"#,
        ),
    ] {
        let mut app = launch_with_config(config);
        // 2. The app answers, with the default size and place
        assert_eq!(main_size(&mut app), (900, 720), "{kind}");
        assert_same_place(main_position(&mut app), default_place, kind);
        app.close();
    }
}

/// Covers: [F-APP-12][FS-01-07] Q4: a saved position on a display that is gone is dropped and the default position is used
/// Ported: card R-07 Q4 "Use the default position, as the actions toolbar does"
#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn main_window_saved_position_on_no_display_is_dropped_for_the_default_position() {
    let default_place = default_position();
    // 1. Two saved positions far outside every display
    for (x, y) in [(30000, 30000), (-30000, -30000)] {
        let mut app = launch_with_config(&format!(
            r#"{{"RememberMainFormPosition":true,"MainFormPosition":{{"X":{x},"Y":{y}}}}}"#
        ));
        // 2. The window is where a window with no saved position is
        assert_same_place(
            main_position(&mut app),
            default_place,
            &format!("saved ({x}, {y})"),
        );
        app.close();
    }
}

/// Covers: [F-APP-12][FS-01-07] resizing writes the size once, when the resize has settled, not once per step; a restart opens at that size
/// Ported: card R-07 "dragging writes once at the end, not per frame" and "size on, resize to 1000x800, restart -> 1000x800"
#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn main_window_resize_is_written_once_at_the_end_and_the_next_start_opens_at_that_size() {
    // 1. Size remembered; a drag of four steps, the last one 1000 x 800
    let mut app = launch_with_config(r#"{"RememberMainFormSize":true}"#);
    let (writes, saved) = drag_and_watch(
        &mut app,
        &[(940.0, 740.0), (960.0, 760.0), (980.0, 780.0), (1000.0, 800.0)],
    );
    // 2. One write, holding the final size
    assert_eq!(writes, 1, "writes of the drag");
    let config: Value = serde_json::from_str(&saved).unwrap();
    assert_eq!(config["MainFormSize"]["Width"].as_f64(), Some(1000.0), "{saved}");
    assert_eq!(config["MainFormSize"]["Height"].as_f64(), Some(800.0), "{saved}");
    app.close();
    // 3. A start with the file the app wrote opens at 1000 x 800
    let mut restarted = launch_with_config(&saved);
    assert_eq!(main_size(&mut restarted), (1000, 800));
    restarted.close();
}

/// Covers: [FS-01-07][F-APP-15] Exit saves the settings synchronously even though the debounced save has not run yet
/// Ported: $TS app-lifecycle.test.ts "[FS-01-07][F-APP-15] Exit saves the settings synchronously even though the async save has not run yet"
#[test]
fn exit_saves_the_settings_synchronously_even_though_the_debounced_save_has_not_run_yet() {
    // 1. A change is made and the app is asked to quit straight away: the edit is only 500 ms debounced, never written yet
    let mut app = Session::start(&options()).unwrap();
    when_idle(&mut app.client).unwrap();
    trigger_job(
        &mut app.client,
        "settings.set",
        json!({ "section": "application", "path": "HotkeyRepeatLimit", "value": 650 }),
    )
    .unwrap();
    app.client.call("tray.pick", json!({ "id": "app:quit" })).unwrap();
    // 2. The process ends with code 0 and the value is on disk
    assert_eq!(app.wait_exit(Duration::from_secs(20)), Some(0), "exit code");
    let text =
        std::fs::read_to_string(app.personal_folder.join("ApplicationConfig.json")).unwrap_or_default();
    let saved: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    assert_eq!(saved["HotkeyRepeatLimit"], 650, "the saved document: {text}");
}

/// The number of times a second launch put the tray icon back, as the app reports it.
fn tray_refreshes(app: &mut Session) -> Option<u64> {
    app.client.call("tray.state", json!({})).ok()?["refreshes"].as_u64()
}

/// Covers: [F-APP-04][FS-01-04] a second launch without arguments puts the tray icon back; one with arguments does not
/// Ported: $TS app-service.ts `planSecondLaunch` (`refreshTray: !hasArguments && showTray`)
#[test]
fn a_second_launch_without_arguments_puts_the_tray_icon_back_and_one_with_arguments_does_not() {
    // 1. The first instance shows its icon and has never put it back
    let mut first = Session::start(&SessionOptions {
        single_instance: true,
        ..options()
    })
    .unwrap();
    when_idle(&mut first.client).unwrap();
    assert_eq!(first.client.call("tray.state", json!({})).unwrap()["shown"], true);
    assert_eq!(tray_refreshes(&mut first), Some(0));
    // 2. A second launch with arguments leaves the icon alone
    assert_eq!(
        second_launch(&first, &["-NoHotkeys"]),
        Some(0),
        "second launch with arguments"
    );
    when_idle(&mut first.client).unwrap();
    assert_eq!(
        tray_refreshes(&mut first),
        Some(0),
        "an icon refresh followed a launch with arguments"
    );
    // 3. A second launch without arguments puts it back once, and it is still shown
    assert_eq!(
        second_launch(&first, &[]),
        Some(0),
        "second launch without arguments"
    );
    wait_for(Duration::from_secs(10), "the tray icon to be put back", || {
        (tray_refreshes(&mut first) == Some(1)).then_some(())
    })
    .unwrap();
    assert_eq!(first.client.call("tray.state", json!({})).unwrap()["shown"], true);
    first.close();
}

/// A file name no other test of this process uses, in the OS temp folder, with nothing in it yet.
fn perf_file(label: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let path = std::env::temp_dir().join(format!(
        "sx-perf-{label}-{}-{}.txt",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_file(&path);
    path
}

/// The launch of a perf test: the tray on, `args`, and `SHAREX_PERF_FILE` (plus `SHAREX_PERF=1` when `perf` is true).
fn perf_options(args: &[&str], file: &Path, perf: bool) -> SessionOptions {
    let mut env = vec![("SHAREX_PERF_FILE".to_owned(), file.to_string_lossy().into_owned())];
    // The switch that turns the marks on; a launch without it must write nothing
    if perf {
        env.push(("SHAREX_PERF".to_owned(), "1".to_owned()));
    }
    SessionOptions {
        args: args.iter().map(|a| (*a).to_owned()).collect(),
        env,
        seed: vec![(
            "ApplicationConfig.json".to_owned(),
            r#"{"ShowTray": true}"#.to_owned(),
        )],
        ..options()
    }
}

/// The lines of the perf file, empty when the file is not there.
fn perf_lines(file: &Path) -> Vec<String> {
    std::fs::read_to_string(file)
        .map(|text| text.lines().map(str::to_owned).collect())
        .unwrap_or_default()
}

/// The index of the lines that name `mark`.
fn mark_lines(lines: &[String], mark: &str) -> Vec<usize> {
    lines
        .iter()
        .enumerate()
        .filter(|(_, line)| line.split_whitespace().last() == Some(mark))
        .map(|(index, _)| index)
        .collect()
}

/// A silent start without the control channel (a start that hides its window does not settle for it), stopped and removed on
/// drop. `perf` turns the marks on; `SHAREX_PERF_FILE` is always set.
struct SilentLaunch {
    child: Child,
    folder: PathBuf,
    file: PathBuf,
}

impl SilentLaunch {
    fn start(label: &str, perf: bool) -> Self {
        let file = perf_file(label);
        let folder = file.with_extension("d");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("ApplicationConfig.json"), r#"{"ShowTray": true}"#).unwrap();
        let mut command = Command::new(env!("CARGO_BIN_EXE_sharex-desktop"));
        command
            .args(["-silent", "-multi"])
            .env("SHAREX_PERSONAL_FOLDER", &folder)
            .env("SHAREX_DOCUMENTS_FOLDER", folder.join("Documents"))
            .env("SHAREX_E2E_SHELL_STUB", "1")
            .env("SHAREX_PERF_FILE", &file)
            // The app ends itself if this test process dies without cleaning up
            .env("SHAREX_E2E_PARENT_PID", std::process::id().to_string())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        // The switch that turns the marks on; a launch without it must write nothing
        if perf {
            command.env("SHAREX_PERF", "1");
        } else {
            command.env_remove("SHAREX_PERF");
        }
        // macOS App Nap would slow an app other windows cover (see `Session::start`)
        #[cfg(target_os = "macos")]
        command.args(["-NSAppSleepDisabled", "YES"]);
        Self {
            child: command.spawn().unwrap(),
            folder,
            file,
        }
    }

    /// Whether the app's own log (in the personal folder) has a line with `needle`.
    fn log_has(&self, needle: &str) -> bool {
        std::fs::read_dir(self.folder.join("Logs"))
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| std::fs::read_to_string(entry.path()).ok())
            .any(|text| text.contains(needle))
    }
}

impl Drop for SilentLaunch {
    fn drop(&mut self) {
        // The app and its folder are this test's own
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.folder);
        let _ = std::fs::remove_file(&self.file);
    }
}

/// Covers: [T3a][P2] a silent start writes `main_entered`, `kernel_ready` and `tray_ready` once each and in that order, and
/// no mark line holds a path or a value (`/` or `=`)
#[test]
fn a_silent_start_writes_the_start_marks_in_order() {
    let app = SilentLaunch::start("start", true);
    // The last start mark of the three is written when the tray exists
    let lines = wait_for(Duration::from_secs(30), "the tray_ready mark", || {
        let lines = perf_lines(&app.file);
        (!mark_lines(&lines, "tray_ready").is_empty()).then_some(lines)
    })
    .unwrap();
    // 1. Each start mark is written exactly once
    let at = |mark: &str| {
        let found = mark_lines(&lines, mark);
        assert_eq!(found.len(), 1, "`{mark}` in {lines:?}");
        found[0]
    };
    let (entered, kernel, tray) = (at("main_entered"), at("kernel_ready"), at("tray_ready"));
    // 2. In the order the start runs them
    assert!(entered < kernel && kernel < tray, "order in {lines:?}");
    // 3. A mark is a name and a time: no path, no title, no setting value
    for line in &lines {
        assert!(
            !line.contains('/') && !line.contains('='),
            "mark line with content: {line}"
        );
    }
}

/// Covers: [P2] without `SHAREX_PERF=1` nothing is measured and no file is written, even when `SHAREX_PERF_FILE` is set
#[test]
fn without_the_perf_variable_nothing_is_written() {
    let app = SilentLaunch::start("off", false);
    // The app has run its whole start when the window hid itself (the line the SilentRun test waits for)
    wait_for(Duration::from_secs(30), "the silent start to finish", || {
        app.log_has("main window: silent start, hidden").then_some(())
    })
    .unwrap();
    // The file is still not there
    assert!(
        !app.file.exists(),
        "a perf file was written without SHAREX_PERF=1: {:?}",
        perf_lines(&app.file)
    );
}

/// Covers: [T3c][P2] a second launch without arguments writes `launch_received` once, and the main window's first frame
/// mark follows it (the frame that shows the window again)
#[test]
fn a_second_launch_writes_launch_received_and_the_window_first_frame_follows() {
    let file = perf_file("wake");
    let mut first = Session::start(&SessionOptions {
        single_instance: true,
        ..perf_options(&[], &file, true)
    })
    .unwrap();
    // 1. The window is hidden to the tray; the marks so far are the start's
    hide_main_window(&mut first);
    let before = perf_lines(&file).len();
    // 2. A second launch without arguments wakes the window
    assert_eq!(second_launch(&first, &[]), Some(0), "second launch");
    wait_for(Duration::from_secs(10), "the main window to show", || {
        (first.client.call("window.state", json!({})).ok()?["visible"] == true).then_some(())
    })
    .unwrap();
    // 3. The first frame of the shown window comes a moment after the window is reported visible
    let lines = wait_for(
        Duration::from_secs(10),
        "the first frame mark after the wake",
        || {
            let lines = perf_lines(&file);
            (mark_lines(&lines[before.min(lines.len())..], "main_window_first_frame").len() == 1)
                .then_some(lines)
        },
    )
    .unwrap();
    let received = mark_lines(&lines, "launch_received");
    assert_eq!(received.len(), 1, "`launch_received` in {lines:?}");
    // 4. The frame mark of the wake is the one after `launch_received`
    let frames = mark_lines(&lines, "main_window_first_frame");
    assert!(
        frames.iter().any(|f| *f > received[0]),
        "no first frame after the wake: {lines:?}"
    );
    first.close();
    let _ = std::fs::remove_file(&file);
}

/// Covers: [T3e][P2] a region capture writes `overlay_first_frame` when its overlay window draws, and a toast writes
/// `toast_first_frame` when its window draws
#[test]
fn the_overlay_and_the_toast_write_their_first_frame_marks() {
    let file = perf_file("windows");
    let layout = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/display-layouts/single")
        .canonicalize()
        .unwrap();
    let mut options = perf_options(&[], &file, true);
    // One fake display: the overlay window of display 1
    options.env.push((
        "SHAREX_E2E_FAKE_CAPTURE".to_owned(),
        layout.to_string_lossy().into_owned(),
    ));
    let mut app = Session::start(&options).unwrap();
    when_idle(&mut app.client).unwrap();
    // 1. Neither mark exists before the windows open
    assert!(mark_lines(&perf_lines(&file), "overlay_first_frame").is_empty());
    assert!(mark_lines(&perf_lines(&file), "toast_first_frame").is_empty());
    // 2. A region capture opens the overlay; its first drawn frame is marked
    trigger_job(
        &mut app.client,
        "capture.region",
        json!({ "settings": { "UseDefaultAfterCaptureJob": false, "AfterCaptureJob": "SaveImageToFile" } }),
    )
    .unwrap();
    wait_for(Duration::from_secs(15), "the overlay_first_frame mark", || {
        (!mark_lines(&perf_lines(&file), "overlay_first_frame").is_empty()).then_some(())
    })
    .unwrap();
    // Escape closes the overlay after its input delay
    std::thread::sleep(Duration::from_millis(700));
    app.client
        .call(
            "ui.key",
            json!({ "key": "Escape", "viewport": "region-overlay-1" }),
        )
        .unwrap();
    when_idle(&mut app.client).unwrap();
    // 3. A toast opens its window; its first drawn content is marked
    trigger_job(
        &mut app.client,
        "notifications.show",
        json!({
            "context": { "title": "ShareX", "text": "A toast", "isImageFile": false },
            "settings": { "toastWindowDuration": 60.0, "toastWindowFadeDuration": 0.0 },
        }),
    )
    .unwrap();
    wait_for(Duration::from_secs(15), "the toast_first_frame mark", || {
        (!mark_lines(&perf_lines(&file), "toast_first_frame").is_empty()).then_some(())
    })
    .unwrap();
    app.close();
    let _ = std::fs::remove_file(&file);
}

/// Covers: [T3e][P2] one region capture started by a hotkey writes six marks, each after the one before: the OS reports the
/// press (`hotkey_pressed`), the hotkeys feature accepts it (`hotkey_received`), the screen is grabbed (`grab_started`,
/// `grab_done`), the overlay's windows are built (`overlay_window_created`) and drawn (`overlay_first_frame`). The five gaps
/// between them are where the time of the real hotkey (T3e) goes (plan card P-05, owner decision D20).
#[test]
fn a_region_capture_writes_the_six_capture_marks_in_order() {
    let file = perf_file("six-marks");
    let layout = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/display-layouts/single")
        .canonicalize()
        .unwrap();
    let mut options = perf_options(&[], &file, true);
    // One fake display, so the grab and the overlay have a screen
    options.env.push((
        "SHAREX_E2E_FAKE_CAPTURE".to_owned(),
        layout.to_string_lossy().into_owned(),
    ));
    let mut app = Session::start(&options).unwrap();
    when_idle(&mut app.client).unwrap();
    // 1. The hotkeys are registered with the OS fake before one can be pressed (the wait itself is the check)
    wait_for(Duration::from_secs(15), "registered hotkeys", || {
        accelerators_of(&mut app.client).ok().filter(|a| !a.is_empty())
    })
    .unwrap();
    // 2. No capture mark exists before the press
    let names = [
        "hotkey_pressed",
        "hotkey_received",
        "grab_started",
        "grab_done",
        "overlay_window_created",
        "overlay_first_frame",
    ];
    // Every one of the six is absent before the press
    for name in names {
        assert!(
            mark_lines(&perf_lines(&file), name).is_empty(),
            "{name} before the press"
        );
    }
    // 3. The first default is the region capture; the press goes through the same sink as a real one
    assert!(press_accelerator(&mut app.client, DEFAULTS[0]).unwrap());
    wait_for(Duration::from_secs(15), "the overlay_first_frame mark", || {
        (!mark_lines(&perf_lines(&file), "overlay_first_frame").is_empty()).then_some(())
    })
    .unwrap();
    // Escape closes the overlay after its input delay
    std::thread::sleep(Duration::from_millis(700));
    app.client
        .call(
            "ui.key",
            json!({ "key": "Escape", "viewport": "region-overlay-1" }),
        )
        .unwrap();
    when_idle(&mut app.client).unwrap();
    // 4. Each mark is written once for this capture, and the file lists them in this order
    let lines = perf_lines(&file);
    let mut last = None;
    // The first line of each mark must come after the first line of the mark before it
    for name in names {
        let at = mark_lines(&lines, name);
        assert!(!at.is_empty(), "no `{name}` mark in {lines:?}");
        let first = at[0];
        assert!(
            last.is_none_or(|before| first > before),
            "`{name}` (line {first}) does not come after the mark before it in {lines:?}"
        );
        last = Some(first);
    }
    // 5. The windows are built, then created by the OS and drawn in passes of their own: the first frame comes at least a
    // millisecond later. Two marks written one after the other by the same pass (the overlay told its host at the same
    // step twice) are microseconds apart and would make the gap between them a lie.
    let at_ms = |name: &str| -> f64 {
        let line = &lines[mark_lines(&lines, name)[0]];
        // `[perf] +811.7ms overlay_first_frame`
        let stamp = line.split_whitespace().nth(1).unwrap();
        stamp
            .trim_start_matches('+')
            .trim_end_matches("ms")
            .parse()
            .unwrap()
    };
    let gap = at_ms("overlay_first_frame") - at_ms("overlay_window_created");
    assert!(
        gap >= 1.0,
        "overlay_first_frame is only {gap} ms after overlay_window_created: {lines:?}"
    );
    // The five gaps of this capture, for the person reading the run (`--nocapture`); they decide nothing here
    let stamps: Vec<f64> = names.iter().map(|name| at_ms(name)).collect();
    let gaps: Vec<String> = stamps.windows(2).map(|w| format!("{:.1}", w[1] - w[0])).collect();
    println!("the five gaps between the six marks, in ms: {}", gaps.join(" | "));
    app.close();
    let _ = std::fs::remove_file(&file);
}

/// The time stamp of the first line that names `mark`, in milliseconds (`[perf] +811.7ms overlay_first_frame`).
fn mark_ms(lines: &[String], mark: &str) -> f64 {
    let line = &lines[mark_lines(lines, mark)[0]];
    // The second word is the stamp
    let stamp = line.split_whitespace().nth(1).unwrap();
    stamp
        .trim_start_matches('+')
        .trim_end_matches("ms")
        .parse()
        .unwrap()
}

/// Covers: [T3e][F7-01] with the main window hidden to the tray (a `-silent` start) a hotkey reaches the kernel within 10 ms of
/// the press (`hotkey_pressed` to `hotkey_received`). eframe delays every repaint request of an invisible window by 100 ms, so
/// until the app takes that delay out the hop is a flat 101 ms (P-05, P7-04); with the window open it is under a millisecond.
#[test]
fn a_hotkey_with_the_main_window_hidden_reaches_the_kernel_within_10_ms() {
    let file = perf_file("hidden-hop");
    let layout = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/display-layouts/single")
        .canonicalize()
        .unwrap();
    let mut options = perf_options(&["-silent"], &file, true);
    // One fake display, so the capture that the press starts has a screen
    options.env.push((
        "SHAREX_E2E_FAKE_CAPTURE".to_owned(),
        layout.to_string_lossy().into_owned(),
    ));
    // The hidden main window keeps repainting, which a settle would call busy
    options.busy_windows = vec!["main".to_owned()];
    let mut app = Session::start(&options).unwrap();
    // 1. The hotkeys are registered with the OS fake before one can be pressed
    wait_for(Duration::from_secs(15), "registered hotkeys", || {
        accelerators_of(&mut app.client).ok().filter(|a| !a.is_empty())
    })
    .unwrap();
    // 2. The start has settled: the tray is up and nothing is drawn any more (the marks of the start are in the file)
    wait_for(Duration::from_secs(15), "the tray_ready mark", || {
        (!mark_lines(&perf_lines(&file), "tray_ready").is_empty()).then_some(())
    })
    .unwrap();
    std::thread::sleep(Duration::from_secs(2));
    // 3. The first default is the region capture; the press goes through the same sink as a real one
    assert!(press_accelerator(&mut app.client, DEFAULTS[0]).unwrap());
    wait_for(Duration::from_secs(15), "the overlay_first_frame mark", || {
        (!mark_lines(&perf_lines(&file), "overlay_first_frame").is_empty()).then_some(())
    })
    .unwrap();
    // 4. The hop from the OS callback to the kernel's handling of the press
    let lines = perf_lines(&file);
    let hop = mark_ms(&lines, "hotkey_received") - mark_ms(&lines, "hotkey_pressed");
    println!("hotkey_pressed to hotkey_received with the main window hidden: {hop:.1} ms");
    // Escape closes the overlay after its input delay
    std::thread::sleep(Duration::from_millis(700));
    app.client
        .call(
            "ui.key",
            json!({ "key": "Escape", "viewport": "region-overlay-1" }),
        )
        .unwrap();
    app.close();
    let _ = std::fs::remove_file(&file);
    assert!(
        hop <= 10.0,
        "the press took {hop:.1} ms to reach the kernel with the main window hidden; the limit is 10 ms: {lines:?}"
    );
}

/// The marks of one region capture from the tray on the fake screen `layout`, whose grab takes 400 ms: the lines of the perf file
/// once the first overlay frame is in. The overlay is closed with Escape and the app ended before it returns.
fn region_capture_marks_with_a_slow_grab(layout: &str, name: &str) -> Vec<String> {
    let file = perf_file(name);
    let layout = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/display-layouts")
        .join(layout)
        .canonicalize()
        .unwrap();
    let mut options = perf_options(&["-silent"], &file, true);
    // The fake displays of the layout, whose grab takes 400 ms
    options.env.push((
        "SHAREX_E2E_FAKE_CAPTURE".to_owned(),
        layout.to_string_lossy().into_owned(),
    ));
    options
        .env
        .push(("SHAREX_E2E_GRAB_DELAY_MS".to_owned(), "400".to_owned()));
    // The hidden main window keeps repainting, which a settle would call busy
    options.busy_windows = vec!["main".to_owned()];
    let mut app = Session::start(&options).unwrap();
    wait_for(Duration::from_secs(15), "registered hotkeys", || {
        accelerators_of(&mut app.client).ok().filter(|a| !a.is_empty())
    })
    .unwrap();
    wait_for(Duration::from_secs(15), "the tray_ready mark", || {
        (!mark_lines(&perf_lines(&file), "tray_ready").is_empty()).then_some(())
    })
    .unwrap();
    std::thread::sleep(Duration::from_secs(2));
    // The first default is the region capture
    assert!(press_accelerator(&mut app.client, DEFAULTS[0]).unwrap());
    wait_for(Duration::from_secs(15), "the overlay_first_frame mark", || {
        (!mark_lines(&perf_lines(&file), "overlay_first_frame").is_empty()).then_some(())
    })
    .unwrap();
    let lines = perf_lines(&file);
    // Escape closes the overlay after its input delay
    std::thread::sleep(Duration::from_millis(700));
    app.client
        .call(
            "ui.key",
            json!({ "key": "Escape", "viewport": "region-overlay-1" }),
        )
        .unwrap();
    app.close();
    let _ = std::fs::remove_file(&file);
    lines
}

/// Covers: [T3e][F7-02] a region capture from the tray makes the overlay window while the screen is still being grabbed: the
/// fake screen takes 400 ms to grab, the window is made within the first half of that, and the first content frame comes after
/// the pixels have arrived and soon after. Before F7-02 the window was made only when the grab was over (P-05: grab 87.4,
/// window created 65.5, first frame 140.5, one after the other).
#[test]
fn the_overlay_window_is_made_while_the_screen_is_still_being_grabbed() {
    let lines = region_capture_marks_with_a_slow_grab("single", "overlap");
    let at = |mark: &str| mark_ms(&lines, mark);
    let (started, done, created, frame) = (
        at("grab_started"),
        at("grab_done"),
        at("overlay_window_created"),
        at("overlay_first_frame"),
    );
    println!(
        "grab_started {started:.1}, window created {created:.1}, grab_done {done:.1}, first frame {frame:.1} (ms since the start)"
    );
    // 1. The window is made during the first half of the grab, not after it
    assert!(
        created - started < 200.0,
        "the window was made {:.1} ms after the grab began; the grab takes 400 ms and the window must not wait for it: {lines:?}",
        created - started
    );
    // 2. The grab really took its 400 ms (the test would prove nothing if it were short)
    assert!(
        done - started >= 390.0,
        "the grab took {:.1} ms: {lines:?}",
        done - started
    );
    // 3. The window is announced once, when it is made, not again when the pixels arrive (one display, one mark: the harness
    // reads the last mark of a press as the last display's window)
    assert_eq!(
        mark_lines(&lines, "overlay_window_created").len(),
        1,
        "the window was announced more than once: {lines:?}"
    );
    // 4. Nothing is drawn before the pixels exist, and the first frame follows them closely (the window was ready)
    assert!(
        frame >= done && frame - done < 100.0,
        "the first frame came {:.1} ms after the grab ended: {lines:?}",
        frame - done
    );
}

/// Covers: [T3e][F7-02] the same on two displays (two hidden windows): both are made during the grab, each announced once, and
/// the first frame follows the pixels closely. The first frame of two windows holds two pictures of different sizes.
#[test]
fn both_overlay_windows_of_two_displays_are_made_while_the_screen_is_still_being_grabbed() {
    let lines = region_capture_marks_with_a_slow_grab("two-mixed-dpi", "overlap-two");
    let at = |mark: &str| mark_ms(&lines, mark);
    let (started, done, frame) = (at("grab_started"), at("grab_done"), at("overlay_first_frame"));
    let created: Vec<f64> = mark_lines(&lines, "overlay_window_created")
        .iter()
        .map(|i| mark_ms(&lines[*i..=*i], "overlay_window_created"))
        .collect();
    println!(
        "grab_started {started:.1}, windows created {created:?}, grab_done {done:.1}, first frame {frame:.1}"
    );
    // 1. One mark per display, both inside the first half of the grab
    assert_eq!(created.len(), 2, "one announcement per display window: {lines:?}");
    assert!(
        created.iter().all(|c| *c - started < 200.0),
        "a window was made late: {lines:?}"
    );
    // 2. The first frame follows the pixels closely
    assert!(
        frame >= done && frame - done < 100.0,
        "the first frame came {:.1} ms after the grab ended: {lines:?}",
        frame - done
    );
}

/// Covers: [P2b] after a silent start `app.counters` lists the seven counters the app registers (their values belong to the
/// cards that count the events)
#[test]
fn app_counters_answers_after_a_silent_start() {
    let mut app = Session::start(&SessionOptions {
        args: vec!["-silent".to_owned()],
        seed: vec![(
            "ApplicationConfig.json".to_owned(),
            r#"{"ShowTray": true}"#.to_owned(),
        )],
        // The hidden main window keeps repainting, which a settle would call busy
        busy_windows: vec!["main".to_owned()],
        ..options()
    })
    .unwrap();
    let counters = sx_e2e_client::harness::app_counters(&mut app.client).unwrap();
    // Every registered name answers, each a number
    for name in [
        "history_opened",
        "window_contents_built",
        "window_contents_dropped",
        "gpu_surface_created",
        "toast_requested",
        "parked_windows",
        "live_ui_objects",
    ] {
        assert!(
            counters.contains_key(name),
            "`{name}` is not listed: {counters:?}"
        );
    }
    app.close();
}

/// Covers: [FS-01-05] Exit while a capture waits in the after-capture window asks first, also with the main window hidden;
/// No keeps the app, Yes ends it with code 0 (architect §9.12, convention §11.4)
#[test]
fn exit_with_a_waiting_capture_asks_and_only_yes_ends_the_app() {
    // 1. A silent start (only the tray), then a capture that stops at the after-capture window
    let mut app = Session::start(&SessionOptions {
        args: vec!["-silent".into()],
        ..options()
    })
    .unwrap();
    when_idle(&mut app.client).unwrap();
    start_capture(&mut app.client, "ShowAfterCaptureWindow, SaveImageToFile").unwrap();
    wait_for_dialog(&mut app.client, "after-capture", "s-pipe-after-continue").unwrap();
    // 2. Exit: the question opens and the app is still there; No closes the question
    for answer in ["s-com-01-no", "s-com-01-yes"] {
        trigger_job(&mut app.client, "jobs.run", json!({ "job": "ExitShareX" })).unwrap();
        wait_for_dialog(&mut app.client, "dialog", "s-com-01-yes").unwrap();
        assert_eq!(
            app.wait_exit(Duration::from_secs(2)),
            None,
            "quit before an answer"
        );
        // The app may be gone before it replies to the Yes click
        let _ = app
            .client
            .call("ui.clickId", json!({ "viewport": "dialog", "id": answer }));
        // 3. No leaves the app and its waiting task; the next round answers Yes
        if answer == "s-com-01-no" {
            assert_eq!(app.wait_exit(Duration::from_secs(2)), None, "quit after No");
            wait_for_dialog(&mut app.client, "after-capture", "s-pipe-after-continue").unwrap();
        }
    }
    assert_eq!(
        app.wait_exit(Duration::from_secs(30)),
        Some(0),
        "exit code after Yes"
    );
}
