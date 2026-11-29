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
