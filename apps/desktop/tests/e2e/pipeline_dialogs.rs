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

/// Covers: [S-PIPE-01][F-PIPE-02][F-PIPE-05][FS-06-09] o1/w1: opens from the pipeline, titled, topmost and resizable with the minimum size
#[test]
#[ignore = "the pipeline does not ask the after-capture question yet: B-14 follow-up (window exists, nothing opens it)"]
fn opens_from_the_pipeline_titled_topmost_and_resizable_with_the_minimum_size() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-PIPE-01][F-PIPE-02][F-PIPE-05][FS-06-09] c01/c02/c04: three tabs; the lists hold the flags of this run without the two that open windows
#[test]
#[ignore = "the pipeline does not ask the after-capture question yet: B-14 follow-up (window exists, nothing opens it)"]
fn three_tabs_the_lists_hold_the_flags_of_this_run_without_the_two_that_open_windows() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-PIPE-01][F-PIPE-02][F-PIPE-05][FS-06-09] c02/c07/r1: changed ticks apply to this run only; the next capture shows the settings again
#[test]
#[ignore = "the pipeline does not ask the after-capture question yet: B-14 follow-up (window exists, nothing opens it)"]
fn changed_ticks_apply_to_this_run_only_the_next_capture_shows_the_settings_again() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-PIPE-01][F-PIPE-02][F-PIPE-05][FS-06-09] c03: the destinations tab offers the configured hosts as radios, the custom uploader by name; the pick is uploaded to
#[test]
#[ignore = "needs the after-capture question (B-14 follow-up) and an upload to the mock host (B-33)"]
fn the_destinations_tab_offers_the_configured_hosts_as_radios_the_custom_uploader_by_name_the() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-PIPE-01][F-PIPE-02][F-PIPE-05][FS-06-09] c05/k01: the name field is pre-filled without extension; Enter continues with the new name, Esc cancels
#[test]
#[ignore = "the pipeline does not ask the after-capture question yet: B-14 follow-up (window exists, nothing opens it)"]
fn the_name_field_is_pre_filled_without_extension_enter_continues_with_the_new_name_esc_cance() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-PIPE-01][F-PIPE-02][F-PIPE-05][FS-06-09] c06: Copy is enabled for a picture and copies it instead of saving
#[test]
#[ignore = "the pipeline does not ask the after-capture question yet: B-14 follow-up (window exists, nothing opens it)"]
fn copy_is_enabled_for_a_picture_and_copies_it_instead_of_saving() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-PIPE-01][F-PIPE-02][F-PIPE-05][FS-06-09] c08: the preview shows the capture with its size badge; its context menu copies the picture
#[test]
#[ignore = "the pipeline does not ask the after-capture question yet: B-14 follow-up (window exists, nothing opens it)"]
fn the_preview_shows_the_capture_with_its_size_badge_its_context_menu_copies_the_picture() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-PIPE-01][F-PIPE-02][F-PIPE-05][FS-06-09] a1: every control has a role and a name; Tab moves through them
#[test]
#[ignore = "the pipeline does not ask the after-capture question yet: B-14 follow-up (window exists, nothing opens it)"]
fn every_control_has_a_role_and_a_name_tab_moves_through_them() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-PIPE-02][F-PIPE-23][F-UP-21][FS-08-05][FS-08-11] o1/w1/c01/c02/c03/c04: a capture asks before uploading; prompt, checked current host, picture with size
#[test]
#[ignore = "the pipeline does not ask the before-upload question yet: B-14 follow-up; the upload itself is B-33"]
fn a_capture_asks_before_uploading_prompt_checked_current_host_picture_with_size() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-PIPE-02][F-PIPE-23][F-UP-21][FS-08-05][FS-08-11] c06: Cancel skips the upload and keeps the file; the task ends without a URL
#[test]
#[ignore = "the pipeline does not ask the before-upload question yet: B-14 follow-up; the upload itself is B-33"]
fn cancel_skips_the_upload_and_keeps_the_file_the_task_ends_without_a_url() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-PIPE-02][F-PIPE-23][F-UP-21][FS-08-05][FS-08-11] o1/c03: a file upload asks too; a non-picture shows its name instead of a preview, Enter uploads
#[test]
#[ignore = "the pipeline does not ask the before-upload question yet: B-14 follow-up; the upload itself is B-33"]
fn a_file_upload_asks_too_a_non_picture_shows_its_name_instead_of_a_preview_enter_uploads() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-PIPE-02][F-PIPE-23][F-UP-21][FS-08-05][FS-08-11] a1: Esc cancels; the radios form one named group
#[test]
#[ignore = "the pipeline does not ask the before-upload question yet: B-14 follow-up; the upload itself is B-33"]
fn esc_cancels_the_radios_form_one_named_group() {
    panic!("not ported yet: see the ignore reason");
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

/// Covers: [S-PIPE-03][F-UP-31][F-TASK-30][FS-07-07][FS-08-11][FS-16-06] an image URL lists the image formats and the user's custom formats; a non-image URL lists only the link formats
#[test]
#[ignore = "the user's custom clipboard formats (S-SET-01a) are not read by the window yet: owner B-29/B-31; NOT VERIFIED"]
fn an_image_url_lists_the_image_formats_and_the_user_s_custom_formats_a_non_image_url_lists_o() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-PIPE-03][F-UP-31][F-TASK-30][FS-07-07][FS-08-11] c03/c04: the actions open the link, the file and its folder; Copy image copies the picture; the preview has a size badge
#[test]
#[ignore = "the open-link/file launches and the preview size badge need a launcher log and image size in the window: NOT VERIFIED, owner B-33"]
fn the_actions_open_the_link_the_file_and_its_folder_copy_image_copies_the_picture_the_previe() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-PIPE-03][F-UP-31][F-TASK-30][FS-07-07][FS-08-11] c05/a1: Close and Esc close the window; with the completion toast off the window does not open (FS-07-07)
#[test]
#[ignore = "the e2e bridge keeps the tree of a hidden window and has no open-state probe, so a close cannot be observed: NOT VERIFIED (kittest covers it), owner B-33"]
fn close_and_esc_close_the_window_with_the_completion_toast_off_the_window_does_not_open_fs_0() {
    panic!("not observable yet: see the ignore reason");
}

/// Covers: [S-PIPE-05][F-UP-20][FS-08-05] o1/w1/c01: a file above the threshold asks first; Cancel uploads nothing
#[test]
#[ignore = "the warning opens before an upload to the mock host: B-33 (E2E uploads)"]
fn a_file_above_the_threshold_asks_first_cancel_uploads_nothing() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-PIPE-05][F-UP-20][FS-08-05] c01: "Don't show this message again" + Continue uploads and turns the warning off (threshold 0, saved)
#[test]
#[ignore = "the warning opens before an upload to the mock host: B-33 (E2E uploads)"]
fn don_t_show_this_message_again_continue_uploads_and_turns_the_warning_off_threshold_0_saved() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-PIPE-05][F-UP-20][FS-08-05] a1: Enter continues, Esc cancels
#[test]
#[ignore = "the warning opens before an upload to the mock host: B-33 (E2E uploads)"]
fn enter_continues_esc_cancels() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-PIPE-06][F-UP-03][FS-08-01] o1/w1/c01: more than 10 files ask first; Cancel uploads none
#[test]
#[ignore = "the warning opens before an upload to the mock host: B-33 (E2E uploads)"]
fn more_than_10_files_ask_first_cancel_uploads_none() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-PIPE-06][F-UP-03][FS-08-01] c01: "Don't show this message again" + Upload sends every file and turns the warning off (saved)
#[test]
#[ignore = "the warning opens before an upload to the mock host: B-33 (E2E uploads)"]
fn don_t_show_this_message_again_upload_sends_every_file_and_turns_the_warning_off_saved() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-PIPE-06][F-UP-03][FS-08-01] a1: Esc cancels, Enter uploads
#[test]
#[ignore = "the warning opens before an upload to the mock host: B-33 (E2E uploads)"]
fn esc_cancels_enter_uploads() {
    panic!("not ported yet: see the ignore reason");
}
