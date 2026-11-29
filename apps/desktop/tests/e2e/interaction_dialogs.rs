//! Port of `$TS` `apps/desktop/e2e/interaction-dialogs.test.ts` (F-PIPE-01, F-PIPE-02, F-PIPE-29): the quick task menu, the
//! after-capture window and the file exists dialog. The pipeline waits for the user at those three points; each outcome
//! is verified on disk and on the clipboard. The file-exists case is ported and run in `pipeline_dialogs.rs`, where its
//! window is covered control by control, and is not repeated here.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::harness::{wait_for, when_idle};
use sx_e2e_client::pipeline::{
    close_pipeline_windows, configure_pipeline, read_clipboard, saved_names, start_capture, wait_for_dialog,
};
use sx_e2e_client::session::{FileSession, Session, SessionOptions, run_test};

static APP: FileSession = OnceLock::new();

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

/// The task list the shell reads: how many tasks the queue shows.
fn task_count(s: &mut Session) -> Result<usize, String> {
    let state = s.client.call("state.inspect", json!({}))?;
    let list: &Value = &state["slices"]["sx_contracts::shared::task_list::TaskList"];
    Ok(list["rows"].as_array().map_or(0, Vec::len))
}

/// Waits for the first saved file (`$TS` `waitFor(screenshotFiles(...).length > 0)`).
fn wait_for_saved_file(s: &mut Session) -> Result<(), String> {
    let folder = s.personal_folder.clone();
    wait_for(Duration::from_secs(15), "saved file", || {
        (!saved_names(&folder).is_empty()).then_some(())
    })
}

/// Covers: [F-PIPE-01][FS-06-02] a preset replaces the flags for this run: 'Save' writes the file; Cancel writes nothing
#[test]
fn a_preset_replaces_the_flags_for_this_run_save_writes_the_file_cancel_writes_nothing() {
    run_test(&APP, &options(), "interaction_dialogs", "quick task menu", |s| {
        close_pipeline_windows(&mut s.client)?;
        configure_pipeline(&mut s.client, &s.personal_folder, &json!({}))?;
        // 1. Choose the "Save" preset (the clipboard-only flag of the settings is replaced)
        start_capture(&mut s.client, "ShowQuickTaskMenu, CopyImageToClipboard")?;
        wait_for_dialog(&mut s.client, "quick-task-menu", "s-pipe-quick-cancel")?;
        s.client.call(
            "ui.clickText",
            json!({ "viewport": "quick-task-menu", "text": "Save" }),
        )?;
        when_idle(&mut s.client)?;
        wait_for_saved_file(s)?;
        assert_eq!(saved_names(&s.personal_folder), ["shot.png"]);
        // 2. Cancel the menu on the next capture: no new task
        let before = task_count(s)?;
        start_capture(&mut s.client, "ShowQuickTaskMenu, CopyImageToClipboard")?;
        wait_for_dialog(&mut s.client, "quick-task-menu", "s-pipe-quick-cancel")?;
        s.client.call(
            "ui.clickId",
            json!({ "viewport": "quick-task-menu", "id": "s-pipe-quick-cancel" }),
        )?;
        std::thread::sleep(Duration::from_millis(500));
        assert_eq!(
            (task_count(s)?, saved_names(&s.personal_folder)),
            (before, vec!["shot.png".to_owned()])
        );
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-PIPE-02][FS-06-02] Continue with a new file name saves under that name; Cancel saves nothing
#[test]
fn continue_with_a_new_file_name_saves_under_that_name_cancel_saves_nothing() {
    run_test(
        &APP,
        &options(),
        "interaction_dialogs",
        "after capture name",
        |s| {
            close_pipeline_windows(&mut s.client)?;
            configure_pipeline(&mut s.client, &s.personal_folder, &json!({}))?;
            // 1. Rename and continue
            start_capture(&mut s.client, "ShowAfterCaptureWindow, SaveImageToFile")?;
            wait_for_dialog(&mut s.client, "after-capture", "s-pipe-after-continue")?;
            sx_e2e_client::editor::fill(&mut s.client, "after-capture", "s-pipe-after-name", "renamed")?;
            s.client.call(
                "ui.clickId",
                json!({ "viewport": "after-capture", "id": "s-pipe-after-continue" }),
            )?;
            when_idle(&mut s.client)?;
            wait_for_saved_file(s)?;
            assert_eq!(saved_names(&s.personal_folder), ["renamed.png"]);
            // 2. Cancel: nothing new
            start_capture(&mut s.client, "ShowAfterCaptureWindow, SaveImageToFile")?;
            wait_for_dialog(&mut s.client, "after-capture", "s-pipe-after-cancel")?;
            s.client.call(
                "ui.clickId",
                json!({ "viewport": "after-capture", "id": "s-pipe-after-cancel" }),
            )?;
            std::thread::sleep(Duration::from_millis(500));
            assert_eq!(saved_names(&s.personal_folder), ["renamed.png"]);
            Ok(())
        },
    )
    .unwrap();
}

/// Covers: [F-PIPE-02][FS-06-02] Copy puts the image on the clipboard only: no file
#[test]
fn copy_puts_the_image_on_the_clipboard_only_no_file() {
    run_test(
        &APP,
        &options(),
        "interaction_dialogs",
        "after capture copy",
        |s| {
            close_pipeline_windows(&mut s.client)?;
            configure_pipeline(&mut s.client, &s.personal_folder, &json!({}))?;
            // Choose Copy in the window; the image lands on the clipboard and no file is written
            start_capture(&mut s.client, "ShowAfterCaptureWindow, SaveImageToFile")?;
            wait_for_dialog(&mut s.client, "after-capture", "s-pipe-after-copy")?;
            s.client.call(
                "ui.clickId",
                json!({ "viewport": "after-capture", "id": "s-pipe-after-copy" }),
            )?;
            when_idle(&mut s.client)?;
            let clipboard = read_clipboard(&mut s.client)?;
            assert_eq!(
                (clipboard.has_image, saved_names(&s.personal_folder).len()),
                (true, 0)
            );
            Ok(())
        },
    )
    .unwrap();
}
