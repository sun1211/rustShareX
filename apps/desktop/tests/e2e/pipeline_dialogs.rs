//! The pipeline dialogs on the real app (plan B-15, card R5-19; `$TS` `pipeline-dialogs.test.ts`).
//!
//! The file-exists window opens end to end (a save with `fileExistAction` Ask finds the name taken), and so does the
//! after-capture window (a capture whose flags name `ShowAfterCaptureWindow`, plan B1). The before-upload, large-file
//! and multi-file windows exist as widgets, but nothing in the pipeline asks their question yet, and the destinations
//! of the after-capture window need the upload engine's choices: those cases have no test yet and are listed in
//! `E2E-REPORT.md` with their reason. Their answers are unit-tested in `features/domain/tasks/tests/ui_ported.rs`.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::harness::{wait_for, when_idle};
use sx_e2e_client::pipeline::{
    capture_with, close_pipeline_windows, configure_pipeline, read_clipboard, saved_names, start_capture,
    wait_for_dialog,
};
use sx_e2e_client::screens::texts_in;
use sx_e2e_client::session::{FileSession, SessionOptions, run_test};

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

static UPLOAD_APP: FileSession = OnceLock::new();

/// The URL the mock host answers with.
const RESULT_URL: &str = "https://cdn.example.test/a.png";

/// The app with the custom uploader pointing at the provider mock.
fn upload_options() -> SessionOptions {
    let list = json!([{
        "Version": "17.0.0", "Name": "e2e", "DestinationType": "ImageUploader, TextUploader, FileUploader",
        "RequestMethod": "POST", "RequestURL": "https://uploads.example.test/upload",
        "Body": "MultipartFormData", "FileFormName": "file", "URL": "{json:link}"
    }]);
    let document = json!({
        "CustomUploadersList": list,
        "CustomImageUploaderSelected": 0, "CustomTextUploaderSelected": 0, "CustomFileUploaderSelected": 0
    });
    SessionOptions {
        seed: vec![("UploadersConfig.json".to_owned(), document.to_string())],
        mock_providers: true,
        ..options()
    }
}

/// Uploads a capture with the after-upload window on and returns the window's tree once it shows.
fn upload_and_open(
    s: &mut sx_e2e_client::session::Session,
    _name: &str,
) -> Result<serde_json::Value, String> {
    // The mock upload host answers with the link the after-upload window must show
    s.server.reply(
        "POST /__host/uploads.example.test/upload",
        sx_e2e_client::mock_http::MockReply {
            body: format!("{{\"link\":\"{RESULT_URL}\"}}").into_bytes(),
            ..Default::default()
        },
    );
    close_pipeline_windows(&mut s.client)?;
    configure_pipeline(&mut s.client, &s.personal_folder, &json!({}))?;
    sx_e2e_client::harness::trigger_job(
        &mut s.client,
        "tasks.configure_upload",
        json!({ "imageDestination": "CustomImageUploader", "afterUpload": 1 }),
    )?;
    capture_with(&mut s.client, "SaveImageToFile, UploadImageToHost")?;
    wait_for_dialog(&mut s.client, "after-upload", "s-pipe-afterupload-copy")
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
        assert!(texts.iter().any(|t| t == "The file already exists"), "{texts:?}");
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

/// Covers: [S-PIPE-03][F-UP-31][F-TASK-30][FS-07-07][FS-08-11] o1/w1/c01: opens after a successful upload; title names the file, not topmost, minimum 760 × 460; header shows the URL
#[test]
fn opens_after_a_successful_upload_title_names_the_file_not_topmost_minimum_760_460_header_sh() {
    run_test(
        &UPLOAD_APP,
        &upload_options(),
        "pipeline_dialogs",
        "after upload opens",
        |s| {
            // The window opens with the result URL as its header; the title and size checks are NOT VERIFIED (no window-frame hook)
            let tree = upload_and_open(s, "a.png")?;
            let texts = texts_in(&tree);
            assert!(texts.iter().any(|t| t == "Upload complete"), "{texts:?}");
            assert!(texts.iter().any(|t| t == RESULT_URL), "{texts:?}");
            Ok(())
        },
    )
    .unwrap();
}

/// Covers: [S-PIPE-03][F-UP-31][F-TASK-30][FS-07-07][FS-08-11] c02/k01: the format rows follow the original order; double-click, Enter and Cmd+C copy the selected row
#[test]
fn the_format_rows_follow_the_original_order_double_click_enter_and_cmd_c_copy_the_selected_r() {
    run_test(
        &UPLOAD_APP,
        &upload_options(),
        "pipeline_dialogs",
        "after upload rows",
        |s| {
            let tree = upload_and_open(s, "a.png")?;
            // 1. The rows of an image URL, in the original's order
            let rows: Vec<String> = sx_e2e_client::screens::test_ids_in(&tree)
                .into_iter()
                .filter(|i| i.starts_with("s-pipe-afterupload-row-"))
                .collect();
            let wanted = ["url", "forumimage", "htmlimage", "wikiimage", "fileuri"]
                .map(|r| format!("s-pipe-afterupload-row-{r}"));
            assert!(wanted.iter().all(|w| rows.contains(w)), "{rows:?}");
            let position = |name: &str| rows.iter().position(|r| r == name).unwrap_or(usize::MAX);
            assert!(
                position(&wanted[0]) < position(&wanted[1]) && position(&wanted[1]) < position(&wanted[2]),
                "{rows:?}"
            );
            // The copy itself goes to the OS clipboard (not the fake): the kittest covers it, NOT VERIFIED here
            Ok(())
        },
    )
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
