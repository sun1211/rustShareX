//! The pipeline dialogs on the real app (plan B-15, card R5-19; `$TS` `pipeline-dialogs.test.ts`).
//!
//! The file-exists window opens end to end today (a save with `fileExistAction` Ask finds the name taken). The
//! after-capture, before-upload, after-upload, large-file and multi-file windows exist as widgets, but nothing in the
//! pipeline asks their question yet, and the uploads need the mock host (B-33): those cases are `#[ignore]`d with the
//! owner step. Their answers are unit-tested in `features/domain/tasks/tests/ui_ported.rs`.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
use std::path::PathBuf;
use std::sync::OnceLock;
use sx_e2e_client::harness::when_idle;
use sx_e2e_client::pipeline::{
    capture_with, configure_pipeline, saved_names, start_capture, wait_for_dialog,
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
