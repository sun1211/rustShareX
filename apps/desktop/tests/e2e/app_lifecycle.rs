//! Port of `$TS` `apps/desktop/e2e/app-lifecycle.test.ts` (flow 01): folders, sandbox, instances, leaving the app.
//!
//! Ported and running: `-sandbox` writes nothing to a settings folder, and `-multi` starts an independent instance.
//! Everything else needs a part of the app that is not built yet (PersonalPath.cfg/policies/Portable file, the region
//! overlay, hidden-window state, settings flush, `-AutoClose`, policies); those tests keep their `$TS` names and stay
//! `#[ignore]` with the reason. Rust-only: a second launch of a single-instance app forwards and exits with 0.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use sx_e2e_client::harness::when_idle;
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

/// Covers: [F-APP-05] default, PersonalPath.cfg, policy, Portable file and -portable pick the folder in that order of precedence
#[test]
#[ignore = "PersonalPath.cfg, the PersonalPath policy and the Portable file are not read yet (config.rs)"]
fn default_personal_path_cfg_policy_portable_file_and_portable_pick_the_folder_in_that_order_of_precedence() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [FS-01-04][F-APP-02][F-APP-04][F-APP-10] -silent starts hidden with tray and hotkeys; a second launch forwards and quits
#[test]
#[ignore = "needs the tray and window state fakes, the default hotkeys (B-18) and the region overlay"]
fn silent_starts_hidden_with_tray_and_hotkeys_a_second_launch_forwards_and_quits() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [FS-01-04][F-APP-03] arguments that arrive while the first instance is still starting run once it is ready, exactly once
#[test]
#[ignore = "needs the region overlay and the job arguments of a forwarded launch"]
fn arguments_that_arrive_while_the_first_instance_is_still_starting_run_once_it_is_ready_exactly_once() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [FS-01-06][F-APP-11] -silent with the tray icon off still shows the main window
#[test]
#[ignore = "needs the showTray setting and the window state fake"]
fn silent_with_the_tray_icon_off_still_shows_the_main_window() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [FS-01-07][F-APP-15] Exit saves the settings synchronously even though the async save has not run yet
#[test]
#[ignore = "needs the settings service wired into the app (B-18)"]
fn exit_saves_the_settings_synchronously_even_though_the_async_save_has_not_run_yet() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [FS-01-08][F-APP-18] the end of the OS session runs the close sequence
#[test]
#[ignore = "needs the session-end fake (platform.fake.*) and the settings service"]
fn the_end_of_the_os_session_runs_the_close_sequence() {
    panic!("not ported yet: see the ignore reason");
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

/// Covers: [F-APP-17][FS-07-04] the app leaves by itself once the queue of the file given on the command line is idle
#[test]
#[ignore = "needs -AutoClose and the task queue wired into the app"]
fn the_app_leaves_by_itself_once_the_queue_of_the_file_given_on_the_command_line_is_idle() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [FS-01-03][F-APP-08][F-SET-09] DisableUpload, DisableUpdateCheck and DisableLogging policies
#[test]
#[ignore = "needs the policy source (SHAREX_E2E_POLICIES) and the settings screens"]
fn disable_upload_disable_update_check_and_disable_logging_policies() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-APP-21] the log goes to Logs/ShareX-Log-yyyy-MM.txt, one file per month
#[test]
#[ignore = "covered by the log_file suite for the file name; the month rollover needs the clock fake"]
fn the_log_goes_to_logs_sharex_log_yyyy_mm_txt_one_file_per_month() {
    panic!("not ported yet: see the ignore reason");
}
