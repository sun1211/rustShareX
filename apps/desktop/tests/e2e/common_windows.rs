//! Port of `$TS` `apps/desktop/e2e/common-windows.test.ts` (S-COM-07, S-REC-03, S-COM-02, S-COM-03): print options and preview,
//! the screen recording options and the input / output box of a custom uploader.
//!
//! Only the input box and the output box (S-COM-02, S-COM-03) run here: they open from a real upload of a custom uploader whose
//! URL holds `{inputbox:…}` and `{outputbox:…}`, against the mock host. The print options window (S-COM-07, plan B-48) and
//! the screen recording options window (S-REC-03, plan B-36) are not built, so their cases have no test yet: their rows stay in
//! `E2E-REPORT.md` as "Ignored" with the missing window as the reason.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::custom_uploaders::seed_library;
use sx_e2e_client::editor::{click, fill};
use sx_e2e_client::harness::{trigger_job, wait_for, when_idle};
use sx_e2e_client::main_window::tasks_of;
use sx_e2e_client::mock_http::MockReply;
use sx_e2e_client::pipeline::{
    close_pipeline_windows, configure_pipeline, dismiss_questions, read_clipboard, start_capture,
    wait_for_dialog,
};
use sx_e2e_client::session::{FileSession, Session, SessionOptions, run_test};

static APP: FileSession = OnceLock::new();

/// The shell's question window: every input, output and message box of an upload opens in it.
const DIALOG: &str = "dialog";

/// The app launch of this file: the one-display fake screen, provider hosts answer from the mock host.
fn options() -> SessionOptions {
    let layout = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/display-layouts/single")
        .canonicalize()
        .expect("the fixture folder exists");
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        env: vec![(
            "SHAREX_E2E_FAKE_CAPTURE".to_owned(),
            layout.to_string_lossy().into_owned(),
        )],
        mock_providers: true,
        ..SessionOptions::default()
    }
}

/// A scripted answer with a status and a text body.
fn reply(status: u16, body: &str) -> MockReply {
    MockReply {
        status,
        body: body.as_bytes().to_vec(),
        ..MockReply::default()
    }
}

/// `beforeEach` of the `$TS` group: a custom image uploader whose URL asks for a name and whose result is shown in an
/// output box, used for every image the capture uploads.
fn asking_uploader(s: &mut Session) -> Result<(), String> {
    // 1. No question, window or task of an earlier case is left (a case that failed half-way leaves its question open)
    dismiss_questions(&mut s.client);
    close_pipeline_windows(&mut s.client)?;
    // 2. The uploader: `{inputbox:Your name|Bob}` in the URL, the result text `shown` in an output box
    let url = s.server.url();
    seed_library(
        &mut s.client,
        &[json!({
            "Version": "21.0.0", "Name": "Asking host", "DestinationType": "ImageUploader", "RequestMethod": "POST",
            "RequestURL": format!("{url}/upload/{{inputbox:Your name|Bob}}"), "Body": "MultipartFormData",
            "FileFormName": "file", "URL": "{json:link}{outputbox:Result|shown}"
        })],
    )?;
    // 3. A capture is saved, then uploaded to that uploader
    configure_pipeline(&mut s.client, &s.personal_folder, &json!({}))?;
    trigger_job(
        &mut s.client,
        "tasks.configure_upload",
        json!({ "imageDestination": "CustomImageUploader", "maxUploadFailRetry": 0 }),
    )
    .map(|_| ())
}

/// Starts the capture that uploads to the asking uploader; the task stops at the input box.
fn start_upload(s: &mut Session) -> Result<(), String> {
    start_capture(&mut s.client, "SaveImageToFile, UploadImageToHost")
}

/// The requests of the mock host to `/upload/…`, as their paths.
fn upload_requests(s: &Session) -> Vec<String> {
    s.server
        .received()
        .into_iter()
        .map(|r| r.url)
        .filter(|u| u.starts_with("/upload/"))
        .collect()
}

/// The title and the size of the question window as the OS reports them: `(title, width, height)`, sizes rounded.
fn question_window(s: &mut Session) -> Result<(String, i64, i64), String> {
    let state = s.client.call("window.state", json!({ "viewport": DIALOG }))?;
    Ok((
        state["title"].as_str().unwrap_or_default().to_owned(),
        state["width"].as_f64().unwrap_or(0.0).round() as i64,
        state["height"].as_f64().unwrap_or(0.0).round() as i64,
    ))
}

/// Covers: [S-COM-02][F-CU-06][F-UI-20] asks with the default value selected; OK sends the typed value; Cancel ends the upload
/// Ported: $TS common-windows.test.ts:189
/// The `$TS` title names "selected" and "Cancel ends the upload", but its body checks neither. Not silent:
/// - "selected" has its own case below (`s_com_02_the_default_value_is_selected_so_typing_replaces_it`, red).
/// - Step 4 presses Cancel and asserts what the original does, not what the title says: `InputBoxWindowIntegration.Show`
///   returns null, the parser appends nothing, and the upload goes on with an empty value (`$TS` `inputBox` returns
///   undefined, the same). The title is therefore wrong; it is kept because the E2E report row carries it (open question).
/// - The window title and size are read from the OS (not in the `$TS` body).
#[test]
fn s_com_02_o1_c01_c02_asks_with_the_default_value_selected_ok_sends_the_typed_value_cancel_ends_the_upload()
{
    run_test(&APP, &options(), "common_windows", "input box", |s| {
        asking_uploader(s)?;
        s.server.reply(
            "POST /upload/Ada",
            reply(200, r#"{"link":"https://mock.example/ada.png"}"#),
        );
        // 1. A capture starts the upload and the input box opens, titled and pre-filled
        start_upload(s)?;
        let tree = wait_for_dialog(&mut s.client, DIALOG, "s-com-02")?;
        assert_eq!(question_window(s)?, ("ShareX - Your name".to_owned(), 520, 220));
        assert_eq!(
            sx_e2e_client::destinations::text_of(&tree, "s-com-02-text").as_deref(),
            Some("Bob")
        );
        // 2. OK with a new value puts it into the request URL
        fill(&mut s.client, DIALOG, "s-com-02-text", "Ada")?;
        click(&mut s.client, DIALOG, "s-com-02-ok")?;
        wait_for(Duration::from_secs(15), "the typed name in the request", || {
            upload_requests(s)
                .contains(&"/upload/Ada".to_owned())
                .then_some(())
        })?;
        // 3. The output box follows with the result text; Close ends it
        wait_for_dialog(&mut s.client, DIALOG, "s-com-03")?;
        click(&mut s.client, DIALOG, "s-com-03-close")?;
        when_idle(&mut s.client)?;
        assert_eq!(upload_requests(s), ["/upload/Ada"]);
        // 4. Cancel gives an empty text (Original: `InputBox.Show` returns null): the request goes out with no name
        start_upload(s)?;
        wait_for_dialog(&mut s.client, DIALOG, "s-com-02")?;
        click(&mut s.client, DIALOG, "s-com-02-cancel")?;
        wait_for_dialog(&mut s.client, DIALOG, "s-com-03")?;
        click(&mut s.client, DIALOG, "s-com-03-close")?;
        when_idle(&mut s.client)?;
        assert_eq!(upload_requests(s), ["/upload/Ada", "/upload/"]);
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-COM-03][F-CU-06][F-UI-20] shows the text read-only; Copy all puts it on the clipboard
/// Ported: $TS common-windows.test.ts:207
/// NOT VERIFIED: "read-only" (no hook reads it, see step 2); the text and Copy all are checked.
#[test]
fn s_com_03_c01_c02_shows_the_text_read_only_copy_all_puts_it_on_the_clipboard() {
    run_test(&APP, &options(), "common_windows", "output box", |s| {
        asking_uploader(s)?;
        // 1. Same flow, answer the input box with the default value
        s.server.reply(
            "POST /upload/Bob",
            reply(200, r#"{"link":"https://mock.example/bob.png"}"#),
        );
        start_upload(s)?;
        wait_for_dialog(&mut s.client, DIALOG, "s-com-02")?;
        click(&mut s.client, DIALOG, "s-com-02-ok")?;
        // 2. The output box shows the evaluated text in a read-only area
        let output = wait_for_dialog(&mut s.client, DIALOG, "s-com-03")?;
        assert_eq!(
            sx_e2e_client::destinations::text_of(&output, "s-com-03-text").as_deref(),
            Some("shown")
        );
        // NOT VERIFIED: that the area is read-only. The tree does not publish the flag or the focus, and the box redraws
        // its text from the request on every frame, so typing into it leaves no trace to read (the mutation
        // `read_only: false` of `render_output_box` kept an earlier check of this step green).
        // 3. Copy all puts the text on the clipboard
        click(&mut s.client, DIALOG, "s-com-03-copy")?;
        wait_for(Duration::from_secs(10), "the copied output", || {
            (read_clipboard(&mut s.client).ok()?.text.as_deref() == Some("shown")).then_some(())
        })?;
        click(&mut s.client, DIALOG, "s-com-03-close")?;
        when_idle(&mut s.client)?;
        // The upload ran to its end: the task is in the list, completed
        let tasks = tasks_of(&mut s.client)?;
        assert_eq!(tasks.last().map(|t| t["phase"].clone()), Some(json!("completed")));
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-COM-02][F-UI-20] the input box opens with its default value selected, so typing replaces it
/// Ported: new case (design S-COM-02 "pre-filled default value, selected"; Original: `InputBoxWindow.OnOpened` calls
/// `InputTextBox.Focus()` then `InputTextBox.SelectAll()`). The `$TS` case of this title fills the box and never types over
/// the default, so it cannot see this.
/// Regression: the box took the focus but selected nothing, so the typed text was appended ("BobAda"); the prompt now selects
/// the default once when it opens (`render_select_all_once`), and this case is red again if that call is removed.
#[test]
fn s_com_02_the_default_value_is_selected_so_typing_replaces_it() {
    run_test(&APP, &options(), "common_windows", "input box selection", |s| {
        asking_uploader(s)?;
        // 1. The input box opens with the default value "Bob"
        start_upload(s)?;
        wait_for_dialog(&mut s.client, DIALOG, "s-com-02")?;
        // 2. Typing without selecting anything first goes to the focused box: a selected default is replaced
        s.client
            .call("ui.text", json!({ "viewport": DIALOG, "text": "Ada" }))?;
        let typed = wait_for(Duration::from_secs(5), "the typed text in the box", || {
            let tree = s.client.inspect(DIALOG).ok()?;
            let shown = sx_e2e_client::destinations::text_of(&tree, "s-com-02-text")?;
            // The box shows something other than the default: the typing arrived
            (shown != "Bob").then_some(shown)
        })?;
        assert_eq!(
            typed, "Ada",
            "the default value was not selected, the typing was appended to it"
        );
        // 3. Nothing is left open for the next case. A stop does not end an open question (the input box is modal, as in
        //    the original: the upload thread stays parked until it is answered), so Cancel answers it first, and the
        //    output box that follows is closed the same way; only then is the queue stopped and cleared
        dismiss_questions(&mut s.client);
        close_pipeline_windows(&mut s.client)
    })
    .unwrap();
}
