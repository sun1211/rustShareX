//! The pipeline dialogs on the real app (plan B-15, card R5-19; `$TS` `pipeline-dialogs.test.ts`).
//!
//! The file-exists window opens end to end (a save with `fileExistAction` Ask finds the name taken), and so does the
//! after-capture window (a capture whose flags name `ShowAfterCaptureWindow`, plan B1). The before-upload window opens when the
//! flags name `ShowBeforeUploadWindow` and the after-upload window after an upload to the mock host (`SHAREX_E2E_UPLOAD_SERVER`,
//! C5), the large-file and multi-file questions are the `$TS` cases that ask before an upload. The destinations tab of the
//! after-capture window needs the upload engine's choices and has no test yet (listed in `E2E-REPORT.md` with its reason).
//!
//! The window facts the control channel cannot read are NOT VERIFIED where a case names them: `window.state` reports the main
//! window only, so the title, minimum size, `alwaysOnTop` and `resizable` of the `$TS` `nativeWindow` have no read path for a
//! secondary window. The settings are the application document's own (`DefaultTaskSettings` of `ApplicationConfig.json`).
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::harness::{read_application_config, wait_for, when_idle};
use sx_e2e_client::main_window::{center_of, tasks_of};
use sx_e2e_client::pipeline::{
    capture_with, close_pipeline_windows, configure_pipeline, read_clipboard, saved_names, shell_log,
    start_capture, wait_for_dialog,
};
use sx_e2e_client::screens::texts_in;
use sx_e2e_client::service_hosts::{set_application, status_reply};
use sx_e2e_client::session::{FileSession, Session, SessionOptions, run_test};
use sx_e2e_client::upload_suites::{
    Checks, clear_clipboard, run_upload_case, trigger_hotkey_job, trigger_job_on_file, uploads_of,
    use_mock_uploader,
};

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

/// The widget ids of the file-exists dialog.
const CANCEL: &str = "s-pipe-exists-cancel";
const NAME: &str = "s-pipe-exists-name";
const RENAME: &str = "s-pipe-exists-rename";

/// Whether the node with this accessibility id is enabled.
fn enabled(tree: &serde_json::Value, id: &str) -> Option<bool> {
    tree["nodes"]
        .as_array()?
        .iter()
        .find(|n| n["id"] == id)
        .and_then(|n| n["enabled"].as_bool())
}

/// Replaces the text of the name field: focus it, select all, type (an empty text just deletes the selection).
fn type_name(s: &mut sx_e2e_client::session::Session, text: &str) -> Result<(), String> {
    // 1. Focus the field
    s.client.call(
        "ui.text",
        json!({ "viewport": "file-exists", "id": NAME, "text": "" }),
    )?;
    // 2. Select its content
    s.client.call(
        "ui.key",
        json!({ "viewport": "file-exists", "key": "A", "modifiers": ["command"] }),
    )?;
    // 3. Type over it, or delete it
    if text.is_empty() {
        s.client
            .call("ui.key", json!({ "viewport": "file-exists", "key": "Backspace" }))?;
    } else {
        s.client
            .call("ui.text", json!({ "viewport": "file-exists", "text": text }))?;
    }
    s.client.settle(std::time::Duration::from_secs(2))
}

/// Saves `shot.png`, then starts a second capture that asks how to save: the file-exists dialog is open on return.
fn ask_again(s: &mut sx_e2e_client::session::Session) -> Result<serde_json::Value, String> {
    // 1. The first capture writes shot.png
    configure_pipeline(&mut s.client, &s.personal_folder, &json!({}))?;
    capture_with(&mut s.client, "SaveImageToFile")?;
    // 2. The second collides and the task waits for the answer
    configure_pipeline(
        &mut s.client,
        &s.personal_folder,
        &json!({ "fileExistAction": "Ask" }),
    )?;
    start_capture(&mut s.client, "SaveImageToFile")?;
    wait_for_dialog(&mut s.client, "file-exists", CANCEL)
}

/// Covers: [S-PIPE-04][F-PIPE-29][FS-06-10] o1/w1/c01/c02/c03/c04: fixed topmost window; header, existing path, name field and the four cards with their files
#[test]
fn fixed_topmost_window_header_existing_path_name_field_and_the_four_cards_with_their_files() {
    run_test(&APP, &options(), "pipeline_dialogs", "file exists window", |s| {
        let tree = ask_again(s)?;
        let texts = texts_in(&tree);
        // The header and the existing path
        // The heading of the old window (`dialog.fileExists.heading`)
        assert!(
            texts.iter().any(|t| t == "A file with this name already exists"),
            "{texts:?}"
        );
        assert!(
            texts.iter().any(|t| t.ends_with("Screenshots/shot.png")),
            "{texts:?}"
        );
        // The cards name the file each would end with
        assert!(texts.iter().any(|t| t == "shot (2).png"), "{texts:?}");
        // The cards and the name field are there with their ids
        for id in [
            "s-pipe-exists-rename",
            "s-pipe-exists-overwrite",
            "s-pipe-exists-unique",
            CANCEL,
            NAME,
        ] {
            assert!(
                sx_e2e_client::screens::test_ids_in(&tree).iter().any(|i| i == id),
                "{id} missing"
            );
        }
        // The name field is pre-filled with the stem
        assert!(texts.iter().any(|t| t == "shot"), "{texts:?}");
        // Use new name is off while the name is unchanged
        assert_eq!(enabled(&tree, RENAME), Some(false));
        // A new name enables it and the card previews the file
        type_name(s, "other")?;
        let tree = s.client.inspect("file-exists")?;
        assert_eq!(enabled(&tree, RENAME), Some(true));
        assert!(
            texts_in(&tree).iter().any(|t| t == "other.png"),
            "{:?}",
            texts_in(&tree)
        );
        // An empty name disables it again
        type_name(s, "")?;
        assert_eq!(enabled(&s.client.inspect("file-exists")?, RENAME), Some(false));
        s.client
            .call("ui.clickId", json!({ "viewport": "file-exists", "id": CANCEL }))?;
        when_idle(&mut s.client)?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-PIPE-04][F-PIPE-29][FS-06-10] k01: Enter uses the new name; Esc cancels the save
#[test]
fn enter_uses_the_new_name_esc_cancels_the_save() {
    run_test(&APP, &options(), "pipeline_dialogs", "file exists keys", |s| {
        // 1. Enter in the field
        ask_again(s)?;
        // Type over the pre-filled "shot"
        type_name(s, "typed")?;
        s.client
            .call("ui.key", json!({ "viewport": "file-exists", "key": "Enter" }))?;
        when_idle(&mut s.client)?;
        assert_eq!(saved_names(&s.personal_folder), ["shot.png", "typed.png"]);
        // 2. Esc: nothing new
        start_capture(&mut s.client, "SaveImageToFile")?;
        wait_for_dialog(&mut s.client, "file-exists", CANCEL)?;
        s.client
            .call("ui.key", json!({ "viewport": "file-exists", "key": "Escape" }))?;
        when_idle(&mut s.client)?;
        assert_eq!(saved_names(&s.personal_folder), ["shot.png", "typed.png"]);
        Ok(())
    })
    .unwrap();
}

/// The widget ids of the after-capture window.
const AFTER_CONTINUE: &str = "s-pipe-after-continue";
const AFTER_CANCEL: &str = "s-pipe-after-cancel";
const AFTER_COPY: &str = "s-pipe-after-copy";
const AFTER_NAME: &str = "s-pipe-after-name";
const AFTER_SAVE: &str = "s-pipe-after-flag-saveimagetofile";
const AFTER_COPY_FLAG: &str = "s-pipe-after-flag-copyimagetoclipboard";

/// The after-capture window of a capture with these flags: open on return. `upload` are the after-upload flag bits of
/// the settings (`CopyURLToClipboard` is bit 8).
fn ask_after_capture(
    s: &mut sx_e2e_client::session::Session,
    flags: &str,
    upload: u32,
) -> Result<Value, String> {
    // 1. No window of an earlier test is left open
    close_pipeline_windows(&mut s.client)?;
    // 2. The settings of the run: save only, a fixed name, the after-upload flags
    configure_pipeline(&mut s.client, &s.personal_folder, &json!({}))?;
    sx_e2e_client::harness::trigger_job(
        &mut s.client,
        "tasks.configure_upload",
        json!({ "afterUpload": upload }),
    )?;
    // 3. The capture stops at the window
    start_capture(&mut s.client, flags)?;
    wait_for_dialog(&mut s.client, "after-capture", AFTER_CONTINUE)
}

/// Clicks a widget of the after-capture window.
fn click_after(s: &mut sx_e2e_client::session::Session, id: &str) -> Result<(), String> {
    s.client
        .call("ui.clickId", json!({ "viewport": "after-capture", "id": id }))
        .map(|_| ())
}

/// The node with this id of an inspect reply.
fn node_of<'a>(tree: &'a Value, id: &str) -> Option<&'a Value> {
    tree["nodes"]
        .as_array()?
        .iter()
        .find(|n| n["id"].as_str() == Some(id))
}

/// Whether the check box `id` is ticked.
fn ticked(tree: &Value, id: &str) -> Result<bool, String> {
    node_of(tree, id)
        .map(|n| n["toggled"] == "True")
        .ok_or_else(|| format!("{id} is not in the tree"))
}

/// Waits (5 s) until `holds` is true for the after-capture window's tree, and returns that tree.
fn wait_after(
    s: &mut sx_e2e_client::session::Session,
    what: &str,
    holds: impl Fn(&Value) -> bool,
) -> Result<Value, String> {
    wait_for(Duration::from_secs(5), what, || {
        s.client.inspect("after-capture").ok().filter(|t| holds(t))
    })
}

/// Covers: [S-PIPE-01][F-PIPE-02][F-PIPE-05][FS-06-09] c01/c02/c04: three tabs; the lists hold the flags of this run without the two that open windows
#[test]
fn three_tabs_the_lists_hold_the_flags_of_this_run_without_the_two_that_open_windows() {
    run_test(&APP, &options(), "pipeline_dialogs", "after capture tabs", |s| {
        // The flags of the run: the window and Save; the after-upload flag of the settings: CopyURLToClipboard
        let tree = ask_after_capture(s, "ShowAfterCaptureWindow, SaveImageToFile", 8)?;
        // 1. Tabs with their labels; "After capture" is selected first
        let mut found: Vec<(f64, &str)> = tree["nodes"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|n| n["role"] == "Tab")
            .filter_map(|n| Some((n["bounds"][0].as_f64()?, n["label"].as_str()?)))
            .collect();
        // The tree lists nodes in no visual order: the tabs read left to right, as on screen
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        let tabs: Vec<&str> = found.into_iter().map(|(_, label)| label).collect();
        assert_eq!(tabs, ["After capture", "Destinations", "After upload"]);
        assert_eq!(
            node_of(&tree, "s-pipe-after-tab-capture").map(|n| n["selected"].clone()),
            Some(json!(true))
        );
        // 2. The after-capture list: settings decide the ticks; the two flags that open windows are not offered
        assert!(ticked(&tree, AFTER_SAVE)?);
        assert!(!ticked(&tree, AFTER_COPY_FLAG)?);
        assert!(node_of(&tree, "s-pipe-after-flag-showaftercapturewindow").is_none());
        assert!(node_of(&tree, "s-pipe-after-flag-showquicktaskmenu").is_none());
        // 3. The after-upload tab lists the after-upload flags with the settings' ticks
        click_after(s, "s-pipe-after-tab-upload")?;
        let tree = wait_after(s, "the upload list", |t| {
            node_of(t, "s-pipe-after-upload-copyurltoclipboard").is_some()
        })?;
        assert!(ticked(&tree, "s-pipe-after-upload-copyurltoclipboard")?);
        assert!(!ticked(&tree, "s-pipe-after-upload-useurlshortener")?);
        s.client
            .call("ui.key", json!({ "viewport": "after-capture", "key": "Escape" }))?;
        when_idle(&mut s.client)?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-PIPE-01][F-PIPE-02][F-PIPE-05][FS-06-09] c02/c07/r1: changed ticks apply to this run only; the next capture shows the settings again
#[test]
fn changed_ticks_apply_to_this_run_only_the_next_capture_shows_the_settings_again() {
    run_test(&APP, &options(), "pipeline_dialogs", "after capture ticks", |s| {
        // 1. Swap "save" for "copy" and continue: the image is on the clipboard and no file is written
        ask_after_capture(s, "ShowAfterCaptureWindow, SaveImageToFile", 8)?;
        click_after(s, AFTER_SAVE)?;
        click_after(s, AFTER_COPY_FLAG)?;
        // The two clicks reach the window one frame apart: continue only once both show
        wait_after(s, "the swapped ticks", |t| {
            ticked(t, AFTER_COPY_FLAG).unwrap_or(false) && !ticked(t, AFTER_SAVE).unwrap_or(true)
        })?;
        click_after(s, AFTER_CONTINUE)?;
        when_idle(&mut s.client)?;
        assert_eq!(
            (
                read_clipboard(&mut s.client)?.has_image,
                saved_names(&s.personal_folder)
            ),
            (true, Vec::<String>::new())
        );
        // 2. The defaults were not touched: the next window ticks "save" again
        start_capture(&mut s.client, "ShowAfterCaptureWindow, SaveImageToFile")?;
        let tree = wait_for_dialog(&mut s.client, "after-capture", AFTER_CONTINUE)?;
        assert!(ticked(&tree, AFTER_SAVE)?);
        click_after(s, AFTER_CANCEL)?;
        when_idle(&mut s.client)?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-PIPE-01][F-PIPE-02][F-PIPE-05][FS-06-09] c05/k01: the name field is pre-filled without extension; Enter continues with the new name, Esc cancels
#[test]
fn the_name_field_is_pre_filled_without_extension_enter_continues_with_the_new_name_esc_cance() {
    run_test(&APP, &options(), "pipeline_dialogs", "after capture name", |s| {
        // 1. Pre-filled from the name pattern (no ".png")
        let tree = ask_after_capture(s, "ShowAfterCaptureWindow, SaveImageToFile", 8)?;
        assert_eq!(
            node_of(&tree, AFTER_NAME).and_then(|n| n["value"].as_str()),
            Some("shot")
        );
        // 2. Enter in the field = Continue
        sx_e2e_client::editor::fill(&mut s.client, "after-capture", AFTER_NAME, "entered")?;
        s.client
            .call("ui.key", json!({ "viewport": "after-capture", "key": "Enter" }))?;
        when_idle(&mut s.client)?;
        let folder = s.personal_folder.clone();
        wait_for(Duration::from_secs(15), "saved file", || {
            (!saved_names(&folder).is_empty()).then_some(())
        })?;
        assert_eq!(saved_names(&s.personal_folder), ["entered.png"]);
        // 3. Esc = Cancel: nothing new
        start_capture(&mut s.client, "ShowAfterCaptureWindow, SaveImageToFile")?;
        wait_for_dialog(&mut s.client, "after-capture", AFTER_CONTINUE)?;
        s.client
            .call("ui.key", json!({ "viewport": "after-capture", "key": "Escape" }))?;
        when_idle(&mut s.client)?;
        assert_eq!(saved_names(&s.personal_folder), ["entered.png"]);
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-PIPE-01][F-PIPE-02][F-PIPE-05][FS-06-09] c06: Copy is enabled for a picture and copies it instead of saving
#[test]
fn copy_is_enabled_for_a_picture_and_copies_it_instead_of_saving() {
    run_test(&APP, &options(), "pipeline_dialogs", "after capture copy", |s| {
        let tree = ask_after_capture(s, "ShowAfterCaptureWindow, SaveImageToFile", 8)?;
        // The design draws Copy beside the file name: accessible name and enabled state (the tooltip is not in the tree)
        let copy = node_of(&tree, AFTER_COPY).ok_or("no copy button")?;
        assert_eq!(
            (copy["label"].as_str(), copy["enabled"].as_bool()),
            (Some("Copy image"), Some(true))
        );
        click_after(s, AFTER_COPY)?;
        when_idle(&mut s.client)?;
        assert_eq!(
            (
                read_clipboard(&mut s.client)?.has_image,
                saved_names(&s.personal_folder)
            ),
            (true, Vec::<String>::new())
        );
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-PIPE-01][F-PIPE-02][F-PIPE-05][FS-06-09] c08: the preview shows the capture with its size badge; its context menu copies the picture
#[test]
fn the_preview_shows_the_capture_with_its_size_badge_its_context_menu_copies_the_picture() {
    run_test(
        &APP,
        &options(),
        "pipeline_dialogs",
        "after capture preview",
        |s| {
            let tree = ask_after_capture(s, "ShowAfterCaptureWindow, SaveImageToFile", 8)?;
            // 1. Picture and badge (the fake display is 320 x 200)
            assert!(node_of(&tree, "s-pipe-preview-image").is_some());
            assert!(
                texts_in(&tree).iter().any(|t| t == "320 × 200"),
                "{:?}",
                texts_in(&tree)
            );
            // 2. Right-click, "Copy preview image" puts it on the clipboard
            let bounds = node_of(&tree, "s-pipe-preview-image")
                .map(|n| n["bounds"].clone())
                .ok_or("no preview")?;
            let at = |i: usize| bounds[i].as_f64().unwrap_or(0.0);
            s.client.call(
                "ui.click",
                json!({
                    "viewport": "after-capture",
                    "x": (at(0) + at(2)) / 2.0, "y": (at(1) + at(3)) / 2.0, "button": "right",
                }),
            )?;
            let menu = wait_after(s, "the preview menu", |t| {
                node_of(t, "s-pipe-preview-copy").is_some()
            })?;
            assert!(
                texts_in(&menu).iter().any(|t| t.contains("Copy preview image")),
                "{:?}",
                texts_in(&menu)
            );
            click_after(s, "s-pipe-preview-copy")?;
            let size = wait_for(Duration::from_secs(5), "clipboard image", || {
                read_clipboard(&mut s.client).ok().and_then(|c| c.image_size)
            })?;
            assert_eq!(size, (320, 200));
            click_after(s, AFTER_CANCEL)?;
            when_idle(&mut s.client)?;
            Ok(())
        },
    )
    .unwrap();
}

/// Covers: [S-PIPE-01][F-PIPE-02][F-PIPE-05][FS-06-09] a1: every control has a role and a name; Tab moves through them
#[test]
fn every_control_has_a_role_and_a_name_tab_moves_through_them() {
    run_test(&APP, &options(), "pipeline_dialogs", "after capture roles", |s| {
        let tree = ask_after_capture(s, "ShowAfterCaptureWindow, SaveImageToFile", 8)?;
        // Buttons, tabs and check boxes are reachable by role and accessible name
        let named = |role: &str, label: &str| {
            tree["nodes"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|n| n["role"] == role && n["label"] == label)
                .count()
        };
        assert_eq!(named("Button", "Continue"), 1);
        assert_eq!(named("Button", "Cancel"), 1);
        let boxes = tree["nodes"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|n| n["role"] == "CheckBox")
            .count();
        assert!(boxes > 5, "{boxes} check boxes");
        assert_eq!(named("TextInput", "File name"), 1);
        // Tab moves the focus to a control inside the dialog
        s.client
            .call("ui.key", json!({ "viewport": "after-capture", "key": "Tab" }))?;
        let focused = wait_for(Duration::from_secs(5), "a focused control", || {
            s.client
                .inspect("after-capture")
                .ok()
                .and_then(|t| t["focus"].as_str().map(str::to_owned))
        })?;
        // The focused control is one of the window's own
        let own = sx_e2e_client::screens::test_ids_in(&s.client.inspect("after-capture")?);
        assert!(own.contains(&focused), "focus is on {focused}, not in {own:?}");
        s.client
            .call("ui.key", json!({ "viewport": "after-capture", "key": "Escape" }))?;
        when_idle(&mut s.client)?;
        Ok(())
    })
    .unwrap();
}

// ---------------------------------------------------------------- the questions and windows around an upload (mock host)

static UPLOADS: FileSession = OnceLock::new();

/// The defaults of `$TS` `beforeEach`: the mock host is the destination of every data type, a fixed capture name, no large-file
/// warning, the multi-file warning on and the link copied after the upload.
fn begin(s: &mut Session) -> Result<(), String> {
    when_idle(&mut s.client)?;
    use_mock_uploader(&mut s.client, &s.server)?;
    // The capture's file name goes by the pipeline's own command: the document's `NameFormatPattern` set below does not reach the
    // pipeline's save step (see `pipeline_flows::the_capture_is_named_by_the_name_format_pattern_of_the_document`)
    configure_pipeline(&mut s.client, &s.personal_folder, &json!({}))?;
    set_application(
        &mut s.client,
        &[
            ("ShowLargeFileSizeWarning", json!(0)),
            ("ShowMultiUploadWarning", json!(true)),
            ("DisableUpload", json!(false)),
            ("ShowClipboardContentViewer", json!(false)),
            // No custom clipboard format of an earlier case stays
            ("ClipboardContentFormats", json!([])),
            ("DefaultTaskSettings.AfterUploadJob", json!("CopyURLToClipboard")),
            (
                "DefaultTaskSettings.UploadSettings.NameFormatPattern",
                json!("shot"),
            ),
            (
                "DefaultTaskSettings.UploadSettings.NameFormatPatternActiveWindow",
                json!(""),
            ),
            (
                "DefaultTaskSettings.ImageSettings.FileExistAction",
                json!("UniqueName"),
            ),
        ],
    )
}

/// Runs one case after `begin`, on the app with the one-display screen and the mock host.
fn run(test: &str, body: impl FnOnce(&mut Session) -> Result<(), String>) {
    run_upload_case(
        &UPLOADS,
        env!("CARGO_BIN_EXE_sharex-desktop"),
        true,
        "pipeline_dialogs",
        test,
        |s: &mut Session| {
            begin(s)?;
            body(s)
        },
    )
    .unwrap();
}

/// Runs one case on an app of its own, after `begin`. The after-upload window remembers the one task it was dismissed for, and the
/// task numbers start again after `app.reset`, so a window dismissed (Close, Esc) by an earlier case would not open for the next
/// case's first upload on the file's shared app (the window is its own state, which a reset does not reach).
fn run_alone(test: &str, body: impl FnOnce(&mut Session) -> Result<(), String>) {
    let options = sx_e2e_client::upload_suites::options(env!("CARGO_BIN_EXE_sharex-desktop"), true)
        .expect("the options");
    let mut app = Session::start(&options).expect("the app starts");
    // A failed or panicking body still ends the app (the session stops its app when dropped)
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        begin(&mut app)?;
        body(&mut app)
    }));
    drop(app);
    // A panic goes on to fail the test with its own message
    match outcome {
        Ok(result) => result.unwrap_or_else(|e| panic!("{test}: {e}")),
        Err(panic) => std::panic::resume_unwind(panic),
    }
}

/// The after-capture and after-upload flags of the next run (`$TS` `withFlags`).
fn with_flags(s: &mut Session, after_capture: &str, after_upload: &str) -> Result<(), String> {
    set_application(
        &mut s.client,
        &[
            ("DefaultTaskSettings.AfterCaptureJob", json!(after_capture)),
            ("DefaultTaskSettings.AfterUploadJob", json!(after_upload)),
        ],
    )
}

/// A capture that stops at a dialog: returns the tree of the window `viewport` once it draws `id` (`$TS` `captureToDialog`).
fn capture_to_dialog(s: &mut Session, viewport: &str, id: &str) -> Result<Value, String> {
    trigger_hotkey_job(&mut s.client, "PrintScreen")?;
    wait_for_dialog(&mut s.client, viewport, id)
}

/// A folder of input files outside the screenshots folder, emptied first (`$TS` `inputFolder`).
fn input_folder(s: &Session, name: &str) -> PathBuf {
    let folder = s.personal_folder.join("e2e-input").join(name);
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("the input folder");
    folder
}

/// Clicks the widget `id` of the window `viewport` and waits for the app to settle.
fn click_in(s: &mut Session, viewport: &str, id: &str) -> Result<(), String> {
    s.client
        .call("ui.clickId", json!({ "viewport": viewport, "id": id }))?;
    s.client.settle(Duration::from_secs(5))
}

/// Presses `key` (with `modifiers`) in the window `viewport`.
fn press_in(s: &mut Session, viewport: &str, key: &str, modifiers: &[&str]) -> Result<(), String> {
    s.client.call(
        "ui.key",
        json!({ "viewport": viewport, "key": key, "modifiers": modifiers }),
    )?;
    s.client.settle(Duration::from_secs(5))
}

/// Gives the widget `id` of the window `viewport` the keyboard focus with Tab, then presses Enter on it (`$TS`
/// `locator.press("Enter")` focuses the element first).
fn press_enter_on(s: &mut Session, viewport: &str, id: &str) -> Result<(), String> {
    // Tab walks the window's controls; at most a dozen stops
    for _ in 0..12 {
        // The focused control is named by its id
        if s.client.inspect(viewport)?["focus"].as_str() == Some(id) {
            return press_in(s, viewport, "Enter", &[]);
        }
        press_in(s, viewport, "Tab", &[])?;
    }
    Err(format!("Tab never focused `{id}` in `{viewport}`"))
}

/// The title and content size of the window `viewport` as the OS reports them (`$TS` `nativeWindow(app)`), `None` once it is closed.
fn window_of(s: &mut Session, viewport: &str) -> Option<Value> {
    s.client
        .call("window.state", json!({ "viewport": viewport }))
        .ok()
}

/// The title of the window `viewport`.
fn title_of(s: &mut Session, viewport: &str) -> String {
    window_of(s, viewport)
        .and_then(|state| state["title"].as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// Whether the button `id` lies inside the window `viewport` (a click on a button below the window's bottom edge cannot land).
fn button_in_view(s: &mut Session, viewport: &str, tree: &Value, id: &str) -> Result<(), String> {
    let height = window_of(s, viewport).and_then(|state| state["height"].as_f64());
    let bottom = node_of(tree, id).and_then(|n| n["bounds"][3].as_f64());
    // The button is reachable when both numbers are known and its bottom edge is not below the window's
    match (bottom, height) {
        (Some(bottom), Some(height)) if bottom <= height => Ok(()),
        _ => Err(format!(
            "`{id}` ends at y {bottom:?}, the window is {height:?} high"
        )),
    }
}

/// The ids of the nodes of `tree` whose role is `role`, in top-to-bottom order.
fn ids_with_role(tree: &Value, role: &str) -> Vec<String> {
    let mut found: Vec<(f64, String)> = tree["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|n| n["role"] == role)
        .filter_map(|n| Some((n["bounds"][1].as_f64()?, n["id"].as_str()?.to_owned())))
        .collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.into_iter().map(|(_, id)| id).collect()
}

/// The phase of the newest task (`$TS` `(await tasksOf(app)).at(-1)?.status`).
fn last_phase(s: &mut Session) -> Result<Value, String> {
    Ok(tasks_of(&mut s.client)?
        .last()
        .map_or(Value::Null, |t| t["phase"].clone()))
}

/// Covers: [S-PIPE-02][F-PIPE-23][F-UP-21][FS-08-05][FS-08-11] o1/w1/c01/c02/c03/c04: a capture asks before uploading; prompt, checked current host, picture with size
/// Ported: $TS pipeline-dialogs.test.ts:179
/// NOT VERIFIED: the minimum size 720 x 460, `alwaysOnTop` and `resizable` (no read path for a secondary window's frame)
#[test]
fn a_capture_asks_before_uploading_prompt_checked_current_host_picture_with_size() {
    run("before_upload_capture", |s| {
        with_flags(
            s,
            "SaveImageToFile, UploadImageToHost, ShowBeforeUploadWindow",
            "CopyURLToClipboard",
        )?;
        let tree = capture_to_dialog(s, "before-upload", "s-pipe-before-upload")?;
        let texts = texts_in(&tree);
        let mut checks = Checks::default();
        // 1. The window root (S-PIPE-02) is drawn and the window is titled "ShareX - Before upload"
        checks.is(
            "the window root s-pipe-02",
            node_of(&tree, "s-pipe-02").is_some(),
            || format!("ids {:?}", sx_e2e_client::screens::test_ids_in(&tree)),
        );
        let title = title_of(s, "before-upload");
        checks.eq("window title", title.as_str(), "ShareX - Before upload");
        // 2. The prompt names the file and the custom uploader in use
        checks.is(
            "the prompt",
            texts.iter().any(|t| {
                t == "shot.png is about to be uploaded to Custom [Mock host]. You may choose a different destination."
            }),
            || format!("texts {texts:?}"),
        );
        // 3. The current host is preselected (a checked radio reads `toggled` True)
        checks.is(
            "the custom image uploader is the checked radio",
            node_of(&tree, "s-pipe-before-dest-imagecustomimageuploader")
                .is_some_and(|n| n["toggled"] == "True"),
            || format!("radios {:?}", ids_with_role(&tree, "RadioButton")),
        );
        // 4. The preview shows the picture with its size badge
        checks.is(
            "the size badge 320 × 200",
            texts.iter().any(|t| t == "320 × 200"),
            || format!("texts {texts:?}"),
        );
        // 5. Upload sends the picture: the button has to lie inside the window for a click to land on it
        checks.is(
            "the Upload button is inside the window",
            button_in_view(s, "before-upload", &tree, "s-pipe-before-upload").is_ok(),
            || button_in_view(s, "before-upload", &tree, "s-pipe-before-upload").unwrap_err(),
        );
        click_in(s, "before-upload", "s-pipe-before-upload")?;
        when_idle(&mut s.client)?;
        checks.eq("uploads at the host", uploads_of(&s.server).len(), 1);
        checks.finish();
        Ok(())
    });
}

/// Covers: [S-PIPE-02][F-PIPE-23][F-UP-21][FS-08-05][FS-08-11] c06: Cancel skips the upload and keeps the file; the task ends without a URL
/// Ported: $TS pipeline-dialogs.test.ts:194
#[test]
fn cancel_skips_the_upload_and_keeps_the_file_the_task_ends_without_a_url() {
    run("before_upload_cancel", |s| {
        with_flags(
            s,
            "SaveImageToFile, UploadImageToHost, ShowBeforeUploadWindow",
            "CopyURLToClipboard",
        )?;
        let tree = capture_to_dialog(s, "before-upload", "s-pipe-before-upload")?;
        // The button has to lie inside the window for the click to land on it
        button_in_view(s, "before-upload", &tree, "s-pipe-before-cancel")?;
        click_in(s, "before-upload", "s-pipe-before-cancel")?;
        when_idle(&mut s.client)?;
        // Nothing reached the host, the capture is on disk and the task did not fail
        assert_eq!(
            (
                uploads_of(&s.server).len(),
                saved_names(&s.personal_folder),
                last_phase(s)?
            ),
            (0, vec!["shot.png".to_owned()], json!("completed"))
        );
        Ok(())
    });
}

/// Covers: [S-PIPE-02][F-PIPE-23][F-UP-21][FS-08-05][FS-08-11] o1/c03: a file upload asks too; a non-picture shows its name instead of a preview, Enter uploads
/// Ported: $TS pipeline-dialogs.test.ts:204
#[test]
fn a_file_upload_asks_too_a_non_picture_shows_its_name_instead_of_a_preview_enter_uploads() {
    run("before_upload_file", |s| {
        with_flags(s, "ShowBeforeUploadWindow", "CopyURLToClipboard")?;
        let file = input_folder(s, "before").join("notes.txt");
        std::fs::write(&file, "hello").expect("notes.txt");
        trigger_job_on_file(&mut s.client, "FileUpload", &file)?;
        let tree = wait_for_dialog(&mut s.client, "before-upload", "s-pipe-before-upload")?;
        let texts = texts_in(&tree);
        let mut checks = Checks::default();
        // 1. The no-preview pane and the file name (the window draws the name as its own label above the pane)
        checks.is(
            "the no-preview pane",
            texts.iter().any(|t| t == "No preview available"),
            || format!("texts {texts:?}"),
        );
        checks.is(
            "the file name notes.txt",
            texts.iter().any(|t| t == "notes.txt"),
            || format!("texts {texts:?}"),
        );
        checks.is(
            "the prompt names notes.txt and the custom uploader",
            texts
                .iter()
                .any(|t| t.contains("notes.txt is about to be uploaded to Custom [Mock host]")),
            || format!("texts {texts:?}"),
        );
        // 2. Enter on the default button uploads
        press_enter_on(s, "before-upload", "s-pipe-before-upload")?;
        when_idle(&mut s.client)?;
        checks.eq("uploads at the host", uploads_of(&s.server).len(), 1);
        checks.finish();
        Ok(())
    });
}

/// Covers: [S-PIPE-02][F-PIPE-23][F-UP-21][FS-08-05][FS-08-11] a1: Esc cancels; the radios form one named group
/// Ported: $TS pipeline-dialogs.test.ts:219
#[test]
fn esc_cancels_the_radios_form_one_named_group() {
    run("before_upload_escape", |s| {
        // 1. Show-before-upload is on, so the capture opens the destination dialog
        with_flags(
            s,
            "SaveImageToFile, UploadImageToHost, ShowBeforeUploadWindow",
            "CopyURLToClipboard",
        )?;
        let tree = capture_to_dialog(s, "before-upload", "s-pipe-before-upload")?;
        let mut checks = Checks::default();
        checks.is(
            "the destinations are radios",
            !ids_with_role(&tree, "RadioButton").is_empty(),
            || "no radio button".to_owned(),
        );
        let groups: Vec<&Value> = tree["nodes"]
            .as_array()
            .into_iter()
            .flatten()
            // Playwright matches `name: "Destination"` as a case-insensitive substring
            .filter(|n| {
                n["role"] == "RadioGroup"
                    && n["label"]
                        .as_str()
                        .is_some_and(|l| l.to_lowercase().contains("destination"))
            })
            .collect();
        checks.eq("radio groups named Destination", groups.len(), 1);
        // 2. Esc cancels: nothing is uploaded, and the task is no longer waiting at the window (the case is named "Esc cancels", so
        //    a task still waiting at an open window is no cancel)
        press_in(s, "before-upload", "Escape", &[])?;
        when_idle(&mut s.client)?;
        checks.eq("uploads at the host", uploads_of(&s.server).len(), 0);
        checks.is(
            "the task left the window",
            last_phase(s)? != json!("running"),
            || format!("the task is {:?}", last_phase(s)),
        );
        checks.finish();
        Ok(())
    });
}

/// The link the mock host answers an upload with (`$TS` `${session.server().url}/i/shot.png`).
fn result_url(s: &Session) -> String {
    format!("{}/i/shot.png", s.server.url())
}

/// Waits (10 s) until the window `viewport` is open and draws the widget `id` and the text `text`; a closed window keeps its last tree,
/// so the OS window list says whether the tree is current and the text says whether it is this upload's.
fn wait_window_showing(s: &mut Session, viewport: &str, id: &str, text: &str) -> Result<Value, String> {
    wait_for(
        Duration::from_secs(10),
        &format!("{viewport} showing `{text}`"),
        || {
            // Closed: the tree left is an old one
            window_of(s, viewport)?;
            let tree = s.client.inspect(viewport).ok()?;
            (node_of(&tree, id).is_some() && texts_in(&tree).iter().any(|t| t == text)).then_some(tree)
        },
    )
    // What the window and the queue show when it does not come is the evidence
    .map_err(|error| {
        let tasks: Vec<(Value, Value)> = tasks_of(&mut s.client)
            .unwrap_or_default()
            .iter()
            .map(|t| (t["id"].clone(), t["phase"].clone()))
            .collect();
        format!(
            "{error}: window {:?}, tasks (id, phase) {tasks:?}",
            window_of(s, viewport)
        )
    })
}

/// Uploads a capture with the after-upload window on and returns the window's tree once it shows (`$TS` `uploadAndOpen`).
fn upload_and_open(s: &mut Session) -> Result<Value, String> {
    // The flags that upload the capture and show the window afterwards, then one capture
    with_flags(
        s,
        "SaveImageToFile, UploadImageToHost",
        "CopyURLToClipboard, ShowAfterUploadWindow",
    )?;
    trigger_hotkey_job(&mut s.client, "PrintScreen")?;
    when_idle(&mut s.client)?;
    let url = result_url(s);
    wait_window_showing(s, "after-upload", "s-pipe-afterupload-copy", &url)
}

/// Covers: [S-PIPE-03][F-UP-31][F-TASK-30][FS-07-07][FS-08-11] o1/w1/c01: opens after a successful upload; title names the file, not topmost, minimum 760 × 460; header shows the URL
/// Ported: $TS pipeline-dialogs.test.ts:240
/// NOT VERIFIED: `alwaysOnTop` false and the minimum size 760 x 460 as window properties (no read path for a secondary window's
/// frame); the content size is checked instead, which a window with that minimum size cannot be smaller than
#[test]
fn opens_after_a_successful_upload_title_names_the_file_not_topmost_minimum_760_460_header_sh() {
    run_alone("after_upload_opens", |s| {
        let tree = upload_and_open(s)?;
        let mut checks = Checks::default();
        // 1. The header shows the URL
        let texts = texts_in(&tree);
        let url = result_url(s);
        checks.is("the header shows the URL", texts.contains(&url), || {
            format!("texts {texts:?}")
        });
        // 2. The title names the file (`/^ShareX - After upload - .*shot\.png$/`)
        let title = title_of(s, "after-upload");
        checks.is(
            "the title names the file",
            title.starts_with("ShareX - After upload - ") && title.ends_with("shot.png"),
            || format!("title `{title}`"),
        );
        // 3. A window with the minimum size 760 x 460 is at least that big
        let size =
            window_of(s, "after-upload").map(|state| (state["width"].as_f64(), state["height"].as_f64()));
        checks.is(
            "the content is at least 760 x 460",
            size.is_some_and(|(w, h)| w >= Some(760.0) && h >= Some(460.0)),
            || format!("size {size:?}"),
        );
        click_in(s, "after-upload", "s-pipe-afterupload-close")?;
        checks.finish();
        Ok(())
    });
}

/// Covers: [S-PIPE-03][F-TASK-27] with `AutoCloseAfterUploadForm` on, the after-upload window closes by itself a minute after it opened
/// Ported: `$TS` `upload-windows.test.tsx` "closes by itself after 60 s only with AutoCloseAfterUploadForm" (Original: `_closeTimer`).
/// Was red until fixed: the Rust window had no timer, so it stayed open until the user closed it.
#[test]
fn the_after_upload_window_closes_by_itself_after_a_minute_when_the_task_asks() {
    run_alone("after_upload_auto_close", |s| {
        // 1. The task's Advanced setting is on, and an upload opens the window
        set_application(
            &mut s.client,
            &[(
                "DefaultTaskSettings.AdvancedSettings.AutoCloseAfterUploadForm",
                json!(true),
            )],
        )?;
        upload_and_open(s)?;
        // 2. Nobody closes it: it is gone within a minute and a few seconds
        wait_for(
            Duration::from_secs(75),
            "the after-upload window to close by itself",
            || window_of(s, "after-upload").is_none().then_some(()),
        )
    });
}

/// Covers: [S-PIPE-03][F-TASK-27] with `AutoCloseAfterUploadForm` off (the default), the window stays open past a minute
/// Ported: `$TS` `upload-windows.test.tsx` (the same case, the `autoClose: false` side).
#[test]
fn the_after_upload_window_stays_open_past_a_minute_when_the_task_does_not_ask() {
    run_alone("after_upload_stays_open", |s| {
        // 1. A default upload opens the window
        upload_and_open(s)?;
        // 2. A minute and a few seconds later it is still there; checked every second so an early close is not missed
        let started = std::time::Instant::now();
        // One look per second until the minute and the margin have passed
        while started.elapsed() < Duration::from_secs(65) {
            // Closed by itself: the failure of this test
            if window_of(s, "after-upload").is_none() {
                return Err(format!(
                    "the window closed by itself after {:?}",
                    started.elapsed()
                ));
            }
            std::thread::sleep(Duration::from_secs(1));
        }
        // 3. The user closes it
        click_in(s, "after-upload", "s-pipe-afterupload-close")?;
        Ok(())
    });
}

/// The ids of the format rows of the after-upload window, top to bottom.
fn format_rows(tree: &Value) -> Vec<String> {
    let mut rows: Vec<(f64, String)> = tree["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|n| Some((n["bounds"][1].as_f64()?, n["id"].as_str()?.to_owned())))
        .filter(|(_, id)| id.starts_with("s-pipe-afterupload-row-"))
        .collect();
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    rows.into_iter()
        .map(|(_, id)| id.trim_start_matches("s-pipe-afterupload-row-").to_owned())
        .collect()
}

/// Waits (5 s) until the clipboard fake holds `want` as text.
fn wait_clipboard_text(s: &mut Session, what: &str, want: &str) -> Result<(), String> {
    wait_for(Duration::from_secs(5), what, || {
        (read_clipboard(&mut s.client).ok()?.text.as_deref() == Some(want)).then_some(())
    })
    .map_err(|e| {
        let held = read_clipboard(&mut s.client).map(|c| c.text);
        format!("{e}: the clipboard holds {held:?}, wanted {want:?}")
    })
}

/// Covers: [S-PIPE-03][F-UP-31][F-TASK-30][FS-07-07][FS-08-11] c02/k01: the format rows follow the original order; double-click, Enter and Cmd+C copy the selected row
/// Ported: $TS pipeline-dialogs.test.ts:254
/// NOT VERIFIED: Cmd+C on the selected row (the control channel cannot make egui's copy event; see step 4)
#[test]
fn the_format_rows_follow_the_original_order_double_click_enter_and_cmd_c_copy_the_selected_r() {
    run_alone("after_upload_rows", |s| {
        let tree = upload_and_open(s)?;
        let url = result_url(s);
        let mut checks = Checks::default();
        // 1. The image URL rows in the original LinkFormatEnum order (no short or thumbnail URL from this host); the ids are
        //    lower case here
        let want: Vec<String> = [
            "url",
            "forumimage",
            "htmlimage",
            "wikiimage",
            "forumlinkedimage",
            "htmllinkedimage",
            "wikilinkedimage",
            "filepath",
            "fileuri",
        ]
        .map(str::to_owned)
        .to_vec();
        checks.eq("the rows in the original order", format_rows(&tree), want);
        // 2. Double-click copies a row
        double_click_row(s, "s-pipe-afterupload-row-forumimage")?;
        wait_clipboard_text(s, "the forum format copied", &format!("[img]{url}[/img]"))?;
        // 3. Enter on the selected row copies it
        click_in(s, "after-upload", "s-pipe-afterupload-row-htmlimage")?;
        press_in(s, "after-upload", "Enter", &[])?;
        wait_clipboard_text(s, "the HTML format copied", &format!("<img src=\"{url}\">"))?;
        // 4. Cmd+C is NOT VERIFIED: the window reads egui's copy event, which the OS integration makes of Cmd+C and the control
        //    channel's `ui.key` does not (it injects the key event only; run, the clipboard kept the HTML text); the button that
        //    copies the same selection stands in for it so the URL row's text is still checked
        click_in(s, "after-upload", "s-pipe-afterupload-row-url")?;
        click_in(s, "after-upload", "s-pipe-afterupload-copy")?;
        wait_clipboard_text(s, "the URL copied", &url)?;
        // 5. "Copy selected format" copies the selected row too
        click_in(s, "after-upload", "s-pipe-afterupload-row-filepath")?;
        click_in(s, "after-upload", "s-pipe-afterupload-copy")?;
        wait_for(Duration::from_secs(5), "the file path copied", || {
            read_clipboard(&mut s.client)
                .ok()?
                .text
                .filter(|t| t.ends_with("shot.png"))
                .map(|_| ())
        })?;
        click_in(s, "after-upload", "s-pipe-afterupload-close")?;
        checks.finish();
        Ok(())
    });
}

/// Double-clicks the row `id` of the after-upload window with the real pointer.
fn double_click_row(s: &mut Session, id: &str) -> Result<(), String> {
    // egui counts presses within 0.3 s as a double and then a triple click, so the pointer is quiet for a moment first
    std::thread::sleep(Duration::from_millis(700));
    let (x, y) = center_of(&s.client.inspect("after-upload")?, id)?;
    s.client.call(
        "ui.click",
        json!({ "viewport": "after-upload", "x": x, "y": y, "button": "left", "double": true }),
    )?;
    s.client.settle(Duration::from_secs(5))
}

/// Covers: [S-PIPE-03][F-UP-31][F-TASK-30][FS-07-07][FS-08-11][FS-16-06] an image URL lists the image formats and the user's custom formats; a non-image URL lists only the link formats
/// Ported: $TS pipeline-dialogs.test.ts:277
#[test]
fn an_image_url_lists_the_image_formats_and_the_user_s_custom_formats_a_non_image_url_lists_o() {
    run_alone("after_upload_custom_formats", |s| {
        let mut checks = Checks::default();
        // 1. A custom clipboard format shows as a Custom row for an image URL
        set_application(
            &mut s.client,
            &[(
                "ClipboardContentFormats",
                json!([{ "Description": "Mine", "Format": "<<$url>>" }]),
            )],
        )?;
        let tree = upload_and_open(s)?;
        let url = result_url(s);
        let custom = node_of(&tree, "s-pipe-afterupload-row-custom-0")
            .and_then(|n| n["label"].as_str().map(str::to_owned))
            .unwrap_or_default();
        checks.is(
            "the custom row holds the formatted URL",
            custom.contains(&format!("<<{url}>>")),
            || format!("the custom row reads `{custom}`, rows {:?}", format_rows(&tree)),
        );
        click_in(s, "after-upload", "s-pipe-afterupload-close")?;
        // 2. A text file's URL is not an image: no image rows and no custom rows
        let file = input_folder(s, "fmt").join("plain.txt");
        std::fs::write(&file, "plain").expect("plain.txt");
        let text_link = json!({ "link": format!("{}/f/plain.txt", s.server.url()) }).to_string();
        s.server.reply("POST /upload", status_reply(200, &text_link));
        trigger_job_on_file(&mut s.client, "FileUpload", &file)?;
        let text_url = format!("{}/f/plain.txt", s.server.url());
        let tree = wait_window_showing(s, "after-upload", "s-pipe-afterupload-copy", &text_url)?;
        let rows = format_rows(&tree);
        checks.is("the url row is listed", rows.contains(&"url".to_owned()), || {
            format!("rows {rows:?}")
        });
        // Matches the image-only row ids and the custom rows
        checks.is(
            "no image rows and no custom rows",
            !rows.iter().any(|id| {
                ["forumimage", "htmlimage", "wikiimage"].contains(&id.as_str()) || id.starts_with("custom-")
            }),
            || format!("rows {rows:?}"),
        );
        click_in(s, "after-upload", "s-pipe-afterupload-close")?;
        set_application(&mut s.client, &[("ClipboardContentFormats", json!([]))])?;
        checks.finish();
        Ok(())
    });
}

/// Covers: [S-PIPE-03][F-UP-31][F-TASK-30][FS-07-07][FS-08-11] c03/c04: the actions open the link, the file and its folder; Copy image copies the picture; the preview has a size badge
/// Ported: $TS pipeline-dialogs.test.ts:298
#[test]
fn the_actions_open_the_link_the_file_and_its_folder_copy_image_copies_the_picture_the_previe() {
    run_alone("after_upload_actions", |s| {
        let tree = upload_and_open(s)?;
        let mut checks = Checks::default();
        // 1. Everything applies to an uploaded picture on disk
        for id in [
            "s-pipe-afterupload-copyimage",
            "s-pipe-afterupload-openlink",
            "s-pipe-afterupload-openfile",
            "s-pipe-afterupload-openfolder",
        ] {
            checks.eq(&format!("{id} is enabled"), enabled(&tree, id), Some(true));
        }
        // 2. The preview has a size badge
        let texts = texts_in(&tree);
        checks.is(
            "the size badge 320 × 200",
            texts.iter().any(|t| t == "320 × 200"),
            || format!("texts {texts:?}"),
        );
        // 3. The open buttons reach the OS (the launcher fake records them); a click lands only on a button inside the window
        for id in [
            "s-pipe-afterupload-openlink",
            "s-pipe-afterupload-openfile",
            "s-pipe-afterupload-openfolder",
            "s-pipe-afterupload-close",
        ] {
            checks.is(
                &format!("{id} is inside the window"),
                button_in_view(s, "after-upload", &tree, id).is_ok(),
                || button_in_view(s, "after-upload", &tree, id).unwrap_err(),
            );
        }
        // The three open actions, each clicked once
        for id in [
            "s-pipe-afterupload-openlink",
            "s-pipe-afterupload-openfile",
            "s-pipe-afterupload-openfolder",
        ] {
            click_in(s, "after-upload", id)?;
        }
        // Three requests are made; what the log holds when they do not come is the evidence
        let log = wait_for(Duration::from_secs(5), "three shell requests", || {
            Some(shell_log(&mut s.client).ok()?).filter(|entries| entries.len() >= 3)
        })
        .unwrap_or_else(|_| shell_log(&mut s.client).unwrap_or_default());
        checks.is("three shell requests", log.len() >= 3, || format!("{log:?}"));
        checks.is(
            "the link was opened",
            log.iter().any(|e| e.target == result_url(s)),
            || format!("{log:?}"),
        );
        checks.is(
            "the file or its folder was opened",
            log.iter()
                .any(|e| e.target.ends_with("shot.png") && e.kind != "url"),
            || format!("{log:?}"),
        );
        // 4. Copy image puts the picture on the clipboard
        clear_clipboard(&mut s.client)?;
        click_in(s, "after-upload", "s-pipe-afterupload-copyimage")?;
        let size = wait_for(Duration::from_secs(5), "the clipboard image", || {
            read_clipboard(&mut s.client).ok()?.image_size
        })?;
        checks.eq("the copied picture", size, (320, 200));
        // Esc closes this window for the next case (the Close button may lie outside it, see above)
        press_in(s, "after-upload", "Escape", &[])?;
        checks.finish();
        Ok(())
    });
}

/// Whether the window `viewport` is open (a closed window keeps its last tree, so the OS window list tells).
fn window_open(s: &mut Session, viewport: &str) -> bool {
    window_of(s, viewport).is_some()
}

/// Covers: [S-PIPE-03][F-UP-31][F-TASK-30][FS-07-07][FS-08-11] c05/a1: Close and Esc close the window; with the completion toast off the window does not open (FS-07-07)
/// Ported: $TS pipeline-dialogs.test.ts:326
#[test]
fn close_and_esc_close_the_window_with_the_completion_toast_off_the_window_does_not_open_fs_0() {
    run_alone("after_upload_close", |s| {
        let mut checks = Checks::default();
        // 1. Close
        let tree = upload_and_open(s)?;
        checks.is(
            "the Close button is inside the window",
            button_in_view(s, "after-upload", &tree, "s-pipe-afterupload-close").is_ok(),
            || button_in_view(s, "after-upload", &tree, "s-pipe-afterupload-close").unwrap_err(),
        );
        click_in(s, "after-upload", "s-pipe-afterupload-close")?;
        let closed_by_close = wait_for(Duration::from_secs(5), "closed by Close", || {
            (!window_open(s, "after-upload")).then_some(())
        })
        .is_ok();
        checks.is("closed by Close", closed_by_close, || {
            "the window is still open".to_owned()
        });
        // A window the click did not close is closed by Esc here, so that step 2 starts from the state `$TS` has
        if !closed_by_close {
            press_in(s, "after-upload", "Escape", &[])?;
        }
        // 2. Esc
        trigger_hotkey_job(&mut s.client, "PrintScreen")?;
        when_idle(&mut s.client)?;
        let url = result_url(s);
        wait_window_showing(s, "after-upload", "s-pipe-afterupload-copy", &url)?;
        press_in(s, "after-upload", "Escape", &[])?;
        let closed_by_esc = wait_for(Duration::from_secs(5), "closed by Esc", || {
            (!window_open(s, "after-upload")).then_some(())
        })
        .is_ok();
        checks.is("closed by Esc", closed_by_esc, || {
            "the window is still open".to_owned()
        });
        // 3. No toast: no window, although the upload succeeded; only judged when the window of step 2 is gone, else its leftover
        //    would read as an opened window
        if closed_by_esc {
            let toast = "DefaultTaskSettings.GeneralSettings.ShowToastNotificationAfterTaskCompleted";
            set_application(&mut s.client, &[(toast, json!(false))])?;
            trigger_hotkey_job(&mut s.client, "PrintScreen")?;
            when_idle(&mut s.client)?;
            // The third upload is done and the app idle: the window would have opened by now
            let opened = window_open(s, "after-upload");
            set_application(&mut s.client, &[(toast, json!(true))])?;
            checks.eq("the window opened", opened, false);
            checks.eq("uploads at the host", uploads_of(&s.server).len(), 3);
        }
        checks.finish();
        Ok(())
    });
}

/// The widget ids of the upload confirmation windows (S-PIPE-05 large file, S-PIPE-06 several files).
const CONFIRM: &str = "upload-confirm";
const CONFIRM_ROOT: &str = "s-pipe-05";
const CONFIRM_OK: &str = "s-pipe-confirm-ok";
const CONFIRM_CANCEL: &str = "s-pipe-confirm-cancel";
const CONFIRM_DONT_SHOW: &str = "s-pipe-confirm-dontshow";

/// A 1.5 MB file and a 1 MB threshold (`$TS` `bigFile`).
fn big_file(s: &mut Session) -> Result<PathBuf, String> {
    // Threshold is 1 MB, so the 1.5 MB file triggers the warning
    with_flags(s, "None", "CopyURLToClipboard")?;
    set_application(
        &mut s.client,
        &[
            ("ShowLargeFileSizeWarning", json!(1)),
            ("BinaryUnits", json!(false)),
        ],
    )?;
    let file = input_folder(s, "large").join("big.bin");
    std::fs::write(&file, vec![1u8; 1_500_000]).expect("big.bin");
    Ok(file)
}

/// Covers: [S-PIPE-05][F-UP-20][FS-08-05] o1/w1/c01: a file above the threshold asks first; Cancel uploads nothing
/// Ported: $TS pipeline-dialogs.test.ts:409
#[test]
fn a_file_above_the_threshold_asks_first_cancel_uploads_nothing() {
    run("large_file_cancel", |s| {
        // 1. Start the upload without waiting: it blocks on the confirmation dialog
        let file = big_file(s)?;
        trigger_job_on_file(&mut s.client, "FileUpload", &file)?;
        let tree = wait_for_dialog(&mut s.client, CONFIRM, CONFIRM_ROOT)?;
        let texts = texts_in(&tree);
        // The title "ShareX - Large file upload", always on top and not resizable are NOT VERIFIED (no window-frame read)
        let mut checks = Checks::default();
        checks.is(
            "the message",
            texts
                .iter()
                .any(|t| t == "You are attempting to upload a large file."),
            || format!("texts {texts:?}"),
        );
        checks.is(
            "the size line",
            texts
                .iter()
                .any(|t| t == "File size: 1.5 MB (warning limit: 1 MB)"),
            || format!("texts {texts:?}"),
        );
        checks.is(
            "the do-not-show-again box is off",
            node_of(&tree, CONFIRM_DONT_SHOW).is_some_and(|n| n["toggled"] == "False"),
            || format!("node {:?}", node_of(&tree, CONFIRM_DONT_SHOW)),
        );
        checks.is(
            "the proceed button reads Continue",
            node_of(&tree, CONFIRM_OK).is_some_and(|n| n["label"] == "Continue"),
            || format!("node {:?}", node_of(&tree, CONFIRM_OK)),
        );
        click_in(s, CONFIRM, CONFIRM_CANCEL)?;
        when_idle(&mut s.client)?;
        checks.eq("uploads at the host", uploads_of(&s.server).len(), 0);
        checks.finish();
        Ok(())
    });
}

/// Covers: [S-PIPE-05][F-UP-20][FS-08-05] c01: "Don't show this message again" + Continue uploads and turns the warning off (threshold 0, saved)
/// Ported: $TS pipeline-dialogs.test.ts:425
#[test]
fn don_t_show_this_message_again_continue_uploads_and_turns_the_warning_off_threshold_0_saved() {
    run("large_file_dont_show", |s| {
        let file = big_file(s)?;
        trigger_job_on_file(&mut s.client, "FileUpload", &file)?;
        wait_for_dialog(&mut s.client, CONFIRM, CONFIRM_ROOT)?;
        click_in(s, CONFIRM, CONFIRM_DONT_SHOW)?;
        click_in(s, CONFIRM, CONFIRM_OK)?;
        when_idle(&mut s.client)?;
        assert_eq!(uploads_of(&s.server).len(), 1);
        // The setting is saved with the threshold 0
        wait_for(Duration::from_secs(10), "the threshold saved", || {
            let saved = read_application_config(&s.personal_folder).ok().flatten()?;
            (saved["ShowLargeFileSizeWarning"] == json!(0)).then_some(())
        })?;
        // The next large file uploads without asking
        trigger_job_on_file(&mut s.client, "FileUpload", &file)?;
        when_idle(&mut s.client)?;
        assert_eq!(uploads_of(&s.server).len(), 2);
        Ok(())
    });
}

/// Covers: [S-PIPE-05][F-UP-20][FS-08-05] a1: Enter continues, Esc cancels
/// Ported: $TS pipeline-dialogs.test.ts:441
#[test]
fn enter_continues_esc_cancels() {
    run("large_file_keys", |s| {
        let file = big_file(s)?;
        // 1. Esc
        trigger_job_on_file(&mut s.client, "FileUpload", &file)?;
        wait_for_dialog(&mut s.client, CONFIRM, CONFIRM_ROOT)?;
        press_in(s, CONFIRM, "Escape", &[])?;
        when_idle(&mut s.client)?;
        // 2. Enter on the default button
        trigger_job_on_file(&mut s.client, "FileUpload", &file)?;
        wait_for_dialog(&mut s.client, CONFIRM, CONFIRM_ROOT)?;
        press_enter_on(s, CONFIRM, CONFIRM_OK)?;
        when_idle(&mut s.client)?;
        assert_eq!(uploads_of(&s.server).len(), 1);
        Ok(())
    });
}

/// A folder of 11 small files (`$TS` `elevenFiles`).
fn eleven_files(s: &mut Session) -> Result<PathBuf, String> {
    with_flags(s, "None", "CopyURLToClipboard")?;
    let folder = input_folder(s, "many");
    // Eleven files: one above the 10-file warning limit
    for i in 0..11 {
        std::fs::write(folder.join(format!("f{i}.txt")), format!("file {i}")).expect("an input file");
    }
    Ok(folder)
}

/// Covers: [S-PIPE-06][F-UP-03][FS-08-01] o1/w1/c01: more than 10 files ask first; Cancel uploads none
/// Ported: $TS pipeline-dialogs.test.ts:467
#[test]
fn more_than_10_files_ask_first_cancel_uploads_none() {
    run("multi_cancel", |s| {
        // 1. Start the folder upload without waiting: it blocks on the confirmation dialog
        let folder = eleven_files(s)?;
        trigger_job_on_file(&mut s.client, "FileUpload", &folder)?;
        let tree = wait_for_dialog(&mut s.client, CONFIRM, CONFIRM_ROOT)?;
        let texts = texts_in(&tree);
        // The title "ShareX - Upload files", always on top and not resizable are NOT VERIFIED (no window-frame read)
        let mut checks = Checks::default();
        checks.is(
            "the message",
            texts
                .iter()
                .any(|t| t == "Are you sure you want to upload 11 files?"),
            || format!("texts {texts:?}"),
        );
        checks.is(
            "the proceed button reads Upload",
            node_of(&tree, CONFIRM_OK).is_some_and(|n| n["label"] == "Upload"),
            || format!("node {:?}", node_of(&tree, CONFIRM_OK)),
        );
        checks.is(
            "no file size line",
            !texts.iter().any(|t| t.starts_with("File size:")),
            || format!("texts {texts:?}"),
        );
        click_in(s, CONFIRM, CONFIRM_CANCEL)?;
        when_idle(&mut s.client)?;
        checks.eq("uploads at the host", uploads_of(&s.server).len(), 0);
        checks.finish();
        Ok(())
    });
}

/// Covers: [S-PIPE-06][F-UP-03][FS-08-01] c01: "Don't show this message again" + Upload sends every file and turns the warning off (saved)
/// Ported: $TS pipeline-dialogs.test.ts:482
#[test]
fn don_t_show_this_message_again_upload_sends_every_file_and_turns_the_warning_off_saved() {
    run("multi_dont_show", |s| {
        // 1. Start the upload; the dialog opens before any file is sent
        let folder = eleven_files(s)?;
        trigger_job_on_file(&mut s.client, "FileUpload", &folder)?;
        wait_for_dialog(&mut s.client, CONFIRM, CONFIRM_ROOT)?;
        // 2. Tick "Don't show this message again" and Upload: every file reaches the host
        click_in(s, CONFIRM, CONFIRM_DONT_SHOW)?;
        click_in(s, CONFIRM, CONFIRM_OK)?;
        wait_for(Duration::from_secs(20), "11 uploads", || {
            (uploads_of(&s.server).len() >= 11).then_some(())
        })?;
        when_idle(&mut s.client)?;
        // 3. The warning is saved off in the document (then turned on again for the next case)
        wait_for(Duration::from_secs(10), "the warning saved off", || {
            let saved = read_application_config(&s.personal_folder).ok().flatten()?;
            (saved["ShowMultiUploadWarning"] == json!(false)).then_some(())
        })?;
        set_application(&mut s.client, &[("ShowMultiUploadWarning", json!(true))])?;
        Ok(())
    });
}

/// Covers: [S-PIPE-06][F-UP-03][FS-08-01] a1: Esc cancels, Enter uploads
/// Ported: $TS pipeline-dialogs.test.ts:495
#[test]
fn esc_cancels_enter_uploads() {
    run("multi_keys", |s| {
        // 1. Esc cancels first, then the same job is run again so Enter can confirm
        let folder = eleven_files(s)?;
        trigger_job_on_file(&mut s.client, "FileUpload", &folder)?;
        wait_for_dialog(&mut s.client, CONFIRM, CONFIRM_ROOT)?;
        press_in(s, CONFIRM, "Escape", &[])?;
        when_idle(&mut s.client)?;
        assert_eq!(uploads_of(&s.server).len(), 0);
        // 2. The second run: Enter on the focused Upload button sends every file
        trigger_job_on_file(&mut s.client, "FileUpload", &folder)?;
        wait_for_dialog(&mut s.client, CONFIRM, CONFIRM_ROOT)?;
        press_enter_on(s, CONFIRM, CONFIRM_OK)?;
        wait_for(Duration::from_secs(20), "11 uploads", || {
            (uploads_of(&s.server).len() >= 11).then_some(())
        })?;
        when_idle(&mut s.client)?;
        Ok(())
    });
}

/// The labels of the radio buttons of a window, top to bottom.
fn radio_labels(tree: &Value) -> Vec<String> {
    let mut found: Vec<(f64, String)> = tree["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|n| n["role"] == "RadioButton")
        .filter_map(|n| Some((n["bounds"][1].as_f64()?, n["label"].as_str()?.to_owned())))
        .collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.into_iter().map(|(_, label)| label).collect()
}

/// Whether the radio button `id` is selected.
fn selected(tree: &Value, id: &str) -> Result<bool, String> {
    node_of(tree, id)
        .map(|n| n["toggled"] == "True")
        .ok_or_else(|| format!("{id} is not in the tree"))
}

/// Opens the after-capture window of an uploading capture and shows its Destinations tab.
fn destinations_tab(s: &mut Session) -> Result<Value, String> {
    with_flags(
        s,
        "ShowAfterCaptureWindow, SaveImageToFile, UploadImageToHost",
        "None",
    )?;
    capture_to_dialog(s, "after-capture", AFTER_CONTINUE)?;
    click_after(s, "s-pipe-after-tab-destinations")?;
    wait_after(s, "the destination radios", |t| !radio_labels(t).is_empty())
}

/// Covers: [S-PIPE-01][F-PIPE-02][F-PIPE-05][FS-06-09] R-04: the destinations tab offers the configured hosts as radios (the
/// custom uploader by name, the saved default selected), the list is the before-upload window's, the chosen host gets this run's
/// upload only and the next capture uses the saved default again
#[test]
fn the_destinations_tab_offers_the_configured_hosts_as_radios_the_custom_uploader_by_name_the() {
    run("after_capture_destinations", |s| {
        const CUSTOM: &str = "s-pipe-after-dest-imagecustomimageuploader";
        const IMGUR: &str = "s-pipe-after-dest-imageimgur";
        // 1. The tab lists the hosts as radios; the custom uploader is named and selected (the saved default)
        let tree = destinations_tab(s)?;
        let labels = radio_labels(&tree);
        assert!(
            labels.iter().any(|l| l == "Custom [Mock host]"),
            "labels {labels:?}"
        );
        assert!(selected(&tree, CUSTOM)?, "the saved default is not selected");
        assert!(!selected(&tree, IMGUR)?, "Imgur is selected without a choice");
        click_after(s, AFTER_CANCEL)?;
        when_idle(&mut s.client)?;
        // 2. The before-upload window of the same app lists the same hosts in the same order
        with_flags(
            s,
            "SaveImageToFile, UploadImageToHost, ShowBeforeUploadWindow",
            "None",
        )?;
        let before = capture_to_dialog(s, "before-upload", "s-pipe-before-upload")?;
        assert_eq!(radio_labels(&before), labels);
        press_in(s, "before-upload", "Escape", &[])?;
        when_idle(&mut s.client)?;
        assert_eq!(uploads_of(&s.server).len(), 0, "a cancelled window uploaded");
        // 3. Choosing Imgur sends this run's upload to Imgur's host, not to the custom one
        destinations_tab(s)?;
        click_after(s, IMGUR)?;
        wait_after(s, "Imgur selected", |t| selected(t, IMGUR).unwrap_or(false))?;
        click_after(s, AFTER_CONTINUE)?;
        wait_for(Duration::from_secs(20), "the upload reached Imgur", || {
            s.server
                .received()
                .iter()
                .any(|r| r.method == "POST" && r.url.starts_with("/__host/api.imgur.com"))
                .then_some(())
        })?;
        when_idle(&mut s.client)?;
        assert_eq!(
            uploads_of(&s.server).len(),
            0,
            "the default host got the upload of the chosen one"
        );
        // 4. The next capture offers the saved default again, and Continue uploads to it
        let tree = destinations_tab(s)?;
        assert!(selected(&tree, CUSTOM)?, "the choice of the last run stayed");
        click_after(s, AFTER_CONTINUE)?;
        wait_for(
            Duration::from_secs(20),
            "the upload reached the custom host",
            || (uploads_of(&s.server).len() == 1).then_some(()),
        )?;
        when_idle(&mut s.client)?;
        Ok(())
    });
}
