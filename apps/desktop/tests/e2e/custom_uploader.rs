//! Custom uploader E2E of `$TS` `custom-uploader.test.ts` (plan P5-21, flow 09, screens S-CU-01, S-CU-01a, S-DEST-06): the settings
//! window edits the library on disk, tests each destination type against the mock host, imports and exports `.sxcu` files
//! (credentials stay out of the JSON and are exported only after the warning), the URL syntax overlay evaluates live, a `{select:…}`
//! uploader asks through the parser select window, and opening a `.sxcu` from the OS asks Yes / No / Cancel.
//!
//! The file has the sixteen `it` blocks of the `$TS` file, one test each, with the same requirement ids and the same flows.
//!
//! What the Rust window cannot report yet is NOT VERIFIED and said where it would be asserted: the minimum size 900 x 620 and
//! `resizable` of the windows (no minimum size field in the window spec until plan Stage F F1, and no hook for `resizable`).
//! Deviations of the window that the cases below read in their Rust form (labelled in the production code): one-line list rows
//! ("title · host"), the key-value error shown as a line under the row, the stored dictionaries in alphabetical key order.
//!
//! A case that fails because the production code is not there yet stays red and says what is missing (the `{select:…}` window
//! of plan step C4 and the `-CustomUploader <file>` launch): it is not ignored.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use sx_e2e_client::custom_uploaders::{
    OVERLAY, TITLE, click, fill, id, open_window, overlay_id, pick, right_click, saved_list, seed_library,
    text, tree, uploaders_file, wait_no_node, wait_node, wait_saved, wait_status, wait_text, wait_text_with,
    window_state,
};
use sx_e2e_client::destinations::{enabled, ids_with, node, query_value, text_of};
use sx_e2e_client::editor::answer_dialog;
use sx_e2e_client::harness::{read_application_config, trigger_job, wait_for, when_idle};
use sx_e2e_client::main_window::tasks_of;
use sx_e2e_client::mock_http::{MockReply, Received};
use sx_e2e_client::pipeline::{
    capture_with, configure_pipeline, read_clipboard, start_capture, wait_for_dialog,
};
use sx_e2e_client::screens::texts_in;
use sx_e2e_client::session::{FileSession, Session, SessionOptions, run_test};

static APP: FileSession = OnceLock::new();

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

/// A custom uploader posting to the mock host (`$TS` `mockUploader`, in the spelling of the settings document); `over` replaces members.
fn mock_uploader(server_url: &str, over: Value) -> Value {
    let mut item = json!({
        "Version": "21.0.0", "Name": "Mock host", "DestinationType": "ImageUploader, TextUploader, FileUploader, URLShortener",
        "RequestMethod": "POST", "RequestURL": format!("{server_url}/upload"), "Body": "MultipartFormData",
        "FileFormName": "file", "URL": "{json:link}",
    });
    // Each member of the override replaces the one of the base
    if let (Some(target), Some(source)) = (item.as_object_mut(), over.as_object()) {
        // One insert per member of the override
        for (key, value) in source {
            target.insert(key.clone(), value.clone());
        }
    }
    item
}

/// A fresh scratch folder `name` for the files a case writes (inside the personal folder, which goes with the app).
fn scratch(s: &Session, name: &str) -> PathBuf {
    let folder = s.personal_folder.join("cu-scratch").join(name);
    // A leftover of an earlier run of the case is removed first
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("the scratch folder");
    folder
}

/// Writes the `.sxcu` file `name` with the JSON `content` into `folder` and returns its path.
fn write_sxcu(folder: &Path, name: &str, content: &Value) -> PathBuf {
    let file = folder.join(name);
    std::fs::write(&file, content.to_string()).expect("the .sxcu file");
    file
}

/// The names of the files in `folder`, sorted (`$TS` `readdirSync`).
fn names_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .expect("the folder")
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// Answers the next "Import..." picker with this file (`$TS` `setInputFiles`).
fn pick_file(s: &mut Session, file: &Path) -> Result<(), String> {
    answer_dialog(&mut s.client, "open", Some(file))
}

/// Answers the next folder picker with this folder (`$TS` `answerOpenDialog`).
fn pick_folder(s: &mut Session, folder: &Path) -> Result<(), String> {
    answer_dialog(&mut s.client, "folder", Some(folder))
}

/// The requests of the mock host whose path starts with `prefix` (`$TS` `requestsTo`).
fn requests_to(s: &Session, prefix: &str) -> Vec<Received> {
    s.server
        .received()
        .into_iter()
        .filter(|r| r.url.starts_with(prefix))
        .collect()
}

/// Waits until the mock host has received a request on the path (`$TS` `waitForRequest`).
fn wait_for_request(s: &Session, prefix: &str) -> Result<(), String> {
    wait_for(Duration::from_secs(20), &format!("request to {prefix}"), || {
        (!requests_to(s, prefix).is_empty()).then_some(())
    })
}

/// Captures, files, text and URLs all go to the custom uploader of their type; the URL goes to the clipboard after the upload
/// (`$TS` `uploadEverythingToCustom`). The capture is saved under the name "Screen shot" so it has a space to encode. The image,
/// text and file destinations are the default task settings of the application document (the upload step follows them on every
/// settings change); the shortener and the after-upload tasks are set on the upload step.
fn upload_everything_to_custom(s: &mut Session) -> Result<(), String> {
    when_idle(&mut s.client)?;
    configure_pipeline(
        &mut s.client,
        &s.personal_folder,
        &json!({ "namePattern": "Screen shot" }),
    )?;
    // 1. The default destinations name the custom uploaders of each type
    for (path, name) in [
        ("DefaultTaskSettings.ImageDestination", "CustomImageUploader"),
        ("DefaultTaskSettings.TextDestination", "CustomTextUploader"),
        ("DefaultTaskSettings.FileDestination", "CustomFileUploader"),
    ] {
        trigger_job(
            &mut s.client,
            "settings.set",
            json!({ "section": "application", "path": path, "value": name }),
        )?;
    }
    // 2. The shortener, the copy-URL task (bit 3) and no retry of a failed upload
    trigger_job(
        &mut s.client,
        "tasks.configure_upload",
        json!({ "shortenerDestination": "CustomURLShortener", "afterUpload": 8, "maxUploadFailRetry": 0 }),
    )
    .map(|_| ())
}

/// A full-screen capture that is saved, uploaded and whose URL is copied, then the queue is idle (`$TS` `triggerJob(app, "PrintScreen")`
/// and `whenIdle`).
fn capture_and_upload(s: &mut Session) -> Result<(), String> {
    capture_with(
        &mut s.client,
        "SaveImageToFile, UploadImageToHost, CopyURLToClipboard",
    )
}

/// Puts text on the clipboard and runs a clipboard job (`ClipboardUpload`) to the end (`$TS` `runClipboardJob`).
fn run_clipboard_job(s: &mut Session, job: &str, text: &str) -> Result<(), String> {
    s.client
        .call("platform.fake.clipboard.write", json!({ "text": text }))?;
    trigger_job(&mut s.client, "jobs.run", json!({ "job": job }))?;
    when_idle(&mut s.client)
}

/// The last task of the list (`$TS` `(await tasksOf(app)).at(-1)`).
fn last_task(s: &mut Session) -> Result<Value, String> {
    tasks_of(&mut s.client)?
        .pop()
        .ok_or_else(|| "the task list is empty".to_owned())
}

/// The name of the file a task works on (`$TS` `fileName`): the last part of its file path.
fn file_name_of(task: &Value) -> String {
    let path = task["filePath"].as_str().unwrap_or_default();
    Path::new(path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Percent-encodes a text like `encodeURIComponent`: everything but letters, digits and `-_.!~*'()` becomes `%XX`.
fn encode_uri_component(text: &str) -> String {
    let mut out = String::new();
    // One byte at a time, as the UTF-8 text is encoded
    for byte in text.bytes() {
        // The characters `encodeURIComponent` leaves alone
        if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// The texts of the response window of the last task, one per line (`$TS` `lastResponse`): the window is opened for the task as
/// its context menu does (`tasks.show_response`); the error of the task is a line of its Result panel and of its Response info.
fn response_texts_of_last_task(s: &mut Session) -> Result<String, String> {
    let task = last_task(s)?;
    trigger_job(
        &mut s.client,
        "tasks.show_response",
        json!({ "task": task["id"] }),
    )?;
    // The window is drawn once its section tabs are there
    wait_for_dialog(&mut s.client, "response", "s-upl-response-nav-result")?;
    Ok(texts_in(&s.client.inspect("response")?).join("\n"))
}

/// Covers: [S-CU-01][FS-09-10][F-CU-02][F-CU-03] opens from the main navigation at 1120 x 760 (min 900 x 620) with the empty library and the 'applied immediately' status
/// Ported: $TS custom-uploader.test.ts:75
/// NOT VERIFIED: the minimum size 900 x 620 and `resizable` (plan Stage F F1: no minimum size field in the window spec yet)
#[test]
fn opens_from_the_main_navigation_at_1120_by_760_with_the_empty_library_and_the_applied_immediately_status() {
    // The status line survives a close and reopen of the window (labelled deviation), so the first open needs an app of its own
    let mut app = Session::start(&options()).expect("the app starts");
    let outcome = (|s: &mut Session| -> Result<(), String> {
        seed_library(&mut s.client, &[])?;
        let page = open_window(&mut s.client)?;
        // 1. Window facts of the design: the title and the size of the content as the OS reports them
        let state = window_state(&mut s.client)?;
        assert_eq!(state["title"], TITLE);
        assert_eq!(
            (state["width"].as_f64(), state["height"].as_f64()),
            (Some(1120.0), Some(760.0))
        );
        // 2. Empty states and the status line
        assert_eq!(
            text_of(&page, &id("empty")).as_deref(),
            Some("Create a custom uploader or import an .sxcu file.")
        );
        assert_eq!(
            text_of(&page, &id("select-hint")).as_deref(),
            Some("Select an uploader to edit")
        );
        assert_eq!(text_of(&page, &id("count")).as_deref(), Some("0 uploaders"));
        assert_eq!(
            text_of(&page, &id("status")).as_deref(),
            Some("Changes are applied immediately.")
        );
        // 3. Without uploaders Duplicate, Remove and Clear all are disabled
        for control in ["duplicate", "remove", "clear"] {
            assert_eq!(
                enabled(&page, &id(control)),
                Some(false),
                "{control} must be disabled"
            );
        }
        Ok(())
    })(&mut app);
    // The app goes whatever the outcome
    app.close();
    outcome.unwrap();
}

/// Covers: [S-CU-01][FS-09-10][F-CU-02][F-CU-03] New / Duplicate / Remove / search / Clear all edit the library saved on disk
/// Ported: $TS custom-uploader.test.ts:91
#[test]
fn new_duplicate_remove_search_and_clear_all_edit_the_library_saved_on_disk() {
    run_test(&APP, &options(), "custom_uploader", "library", |s| {
        seed_library(&mut s.client, &[])?;
        open_window(&mut s.client)?;
        // 1. New creates and selects a POST multipart uploader
        click(&mut s.client, &id("new"))?;
        wait_node(&mut s.client, &id("item-0"))?;
        wait_status(&mut s.client, "A new custom uploader was created.")?;
        // The tab of an earlier case is kept by the window, so Overview is chosen
        click(&mut s.client, &id("tab-overview"))?;
        fill(&mut s.client, &id("name"), "First")?;
        click(&mut s.client, &id("tab-request"))?;
        fill(&mut s.client, &id("request-url"), "https://first.example.com/up")?;
        wait_saved(&s.personal_folder, &["https://first.example.com/up"])?;
        // 2. Duplicate copies the selected uploader to the end and selects it
        click(&mut s.client, &id("duplicate"))?;
        wait_node(&mut s.client, &id("item-1"))?;
        wait_status(&mut s.client, "The custom uploader was duplicated.")?;
        wait_text(&mut s.client, &id("count"), "2 uploaders")?;
        // 3. Search filters by title / host / URL with the "x of y" count
        click(&mut s.client, &id("tab-overview"))?;
        fill(&mut s.client, &id("name"), "Second")?;
        fill(&mut s.client, &id("search"), "second")?;
        wait_text(&mut s.client, &id("count"), "1 of 2")?;
        fill(&mut s.client, &id("search"), "nothing-matches")?;
        wait_text(&mut s.client, &id("empty"), "No uploaders match this search.")?;
        fill(&mut s.client, &id("search"), "")?;
        // 4. Remove deletes the selected one
        click(&mut s.client, &id("item-1"))?;
        click(&mut s.client, &id("remove"))?;
        wait_no_node(&mut s.client, &id("item-1"))?;
        wait_status(&mut s.client, "The custom uploader was removed.")?;
        // 5. Clear all asks first; Cancel keeps, confirm empties the list on disk
        click(&mut s.client, &id("clear"))?;
        wait_text(
            &mut s.client,
            &id("clear-message"),
            "Remove all custom uploaders?",
        )?;
        click(&mut s.client, &id("clear-no"))?;
        wait_no_node(&mut s.client, &id("clear-dialog"))?;
        assert!(
            node(&tree(&mut s.client)?, &id("item-0")).is_some(),
            "Cancel must keep the uploader"
        );
        click(&mut s.client, &id("clear"))?;
        click(&mut s.client, &id("clear-yes"))?;
        wait_node(&mut s.client, &id("empty"))?;
        wait_for(Duration::from_secs(15), "cleared on disk", || {
            (!uploaders_file(&s.personal_folder).contains("first.example.com")).then_some(())
        })?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-CU-01][FS-09-10][F-CU-02][F-CU-03] every editor tab edits its fields: capabilities, method, parameters, headers, body types, response templates and variable menus
/// Ported: $TS custom-uploader.test.ts:131
#[test]
fn every_editor_tab_edits_its_fields_capabilities_method_parameters_headers_body_types_response_templates_and_variable_menus()
 {
    run_test(&APP, &options(), "custom_uploader", "editor-tabs", |s| {
        let url = s.server.url();
        seed_library(&mut s.client, &[mock_uploader(&url, json!({}))])?;
        open_window(&mut s.client)?;
        click(&mut s.client, &id("item-0"))?;
        // 1. Overview: header shows title + host, capabilities toggle the destination flags
        click(&mut s.client, &id("tab-overview"))?;
        wait_text(&mut s.client, &id("editor-title"), "Mock host")?;
        click(&mut s.client, &id("flag-urlsharingservice"))?;
        wait_saved(&s.personal_folder, &["URLSharingService"])?;
        // 2. Request: method, parameters and headers (the method options are GET POST PUT PATCH DELETE, PUT is the third)
        click(&mut s.client, &id("tab-request"))?;
        pick(&mut s.client, &id("method"), 2)?;
        click(&mut s.client, &id("parameters-add"))?;
        fill(&mut s.client, &id("parameters-name-0"), "album")?;
        fill(&mut s.client, &id("parameters-value-0"), "e2e")?;
        click(&mut s.client, &id("headers-add"))?;
        fill(&mut s.client, &id("headers-name-0"), "X-Client")?;
        fill(&mut s.client, &id("headers-value-0"), "sharex")?;
        wait_saved(&s.personal_folder, &["\"PUT\""])?;
        // Right-click on the request URL offers the input variables; picking one inserts it
        right_click(&mut s.client, &id("request-url"))?;
        wait_node(&mut s.client, &id("request-url-variables"))?;
        click(&mut s.client, &id("request-url-var-input"))?;
        wait_text_with(&mut s.client, &id("request-url"), "holds {input}", |t| {
            t.contains("{input}")
        })?;
        // 3. Body: multipart shows arguments + file form name; JSON shows the data editor with Beautify / Minify; Binary has no fields
        click(&mut s.client, &id("tab-body"))?;
        assert_eq!(text(&mut s.client, &id("file-form-name"))?, "file");
        wait_node(&mut s.client, &id("arguments"))?;
        pick(&mut s.client, &id("body-type"), 3)?;
        fill(&mut s.client, &id("data"), "{\"a\":1,\"b\":[2]}")?;
        click(&mut s.client, &id("beautify"))?;
        wait_text_with(&mut s.client, &id("data"), "beautified", |t| t.contains('\n'))?;
        click(&mut s.client, &id("minify"))?;
        wait_text(&mut s.client, &id("data"), "{\"a\":1,\"b\":[2]}")?;
        pick(&mut s.client, &id("body-type"), 5)?;
        wait_text(
            &mut s.client,
            &id("no-body-fields"),
            "This body type has no additional fields.",
        )?;
        // 4. Response: the four templates are saved
        click(&mut s.client, &id("tab-response"))?;
        fill(&mut s.client, &id("thumbnail-url"), "{json:thumb}")?;
        fill(&mut s.client, &id("deletion-url"), "{json:delete}")?;
        fill(&mut s.client, &id("error-message"), "{json:error}")?;
        wait_saved(
            &s.personal_folder,
            &["{json:thumb}", "{json:delete}", "{json:error}"],
        )?;
        right_click(&mut s.client, &id("result-url"))?;
        wait_node(&mut s.client, &id("result-url-variables"))?;
        // 5. The parameter and the header rows are in the saved file with their names (`$TS` waits for them together with the
        // method; they are checked last here so the tabs above run to the end whatever the file holds)
        wait_saved(&s.personal_folder, &["\"album\"", "\"X-Client\""])?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-CU-01][FS-09-10][F-CU-02][F-CU-03] Test runs each destination type against the mock host and shows the response; the text test asks for its text first
/// Ported: $TS custom-uploader.test.ts:176
#[test]
fn test_runs_each_destination_type_against_the_mock_host_and_shows_the_response_the_text_test_asks_for_its_text_first()
 {
    run_test(&APP, &options(), "custom_uploader", "test-tab", |s| {
        let url = s.server.url();
        seed_library(&mut s.client, &[mock_uploader(&url, json!({}))])?;
        s.server.reply(
            "POST /upload",
            reply(200, "{\"link\":\"https://mock.example/x.png\"}"),
        );
        open_window(&mut s.client)?;
        click(&mut s.client, &id("item-0"))?;
        click(&mut s.client, &id("tab-test"))?;
        // 1. Image test: one multipart upload reaches the host and the response window opens with the parsed URL
        click(&mut s.client, &id("test-imageuploader"))?;
        wait_node(&mut s.client, &id("result-dialog"))?;
        wait_text(
            &mut s.client,
            &id("result-link"),
            "URL: https://mock.example/x.png",
        )?;
        assert_eq!(requests_to(s, "/upload").len(), 1);
        wait_status(&mut s.client, "Test completed.")?;
        click(&mut s.client, &id("result-close"))?;
        // 2. Text test: the text window first (Cancel runs nothing), then the typed text is uploaded
        click(&mut s.client, &id("test-textuploader"))?;
        wait_node(&mut s.client, &id("text-test"))?;
        click(&mut s.client, &id("text-test-cancel"))?;
        wait_no_node(&mut s.client, &id("text-test"))?;
        assert_eq!(requests_to(s, "/upload").len(), 1, "Cancel must run nothing");
        click(&mut s.client, &id("test-textuploader"))?;
        wait_node(&mut s.client, &id("text-test"))?;
        fill(&mut s.client, &id("text-test-input"), "hello from e2e")?;
        click(&mut s.client, &id("text-test-run"))?;
        wait_node(&mut s.client, &id("result-dialog"))?;
        let last = requests_to(s, "/upload").pop().expect("a request");
        assert!(
            String::from_utf8_lossy(&last.body).contains("hello from e2e"),
            "the text test uploads the typed text"
        );
        click(&mut s.client, &id("result-close"))?;
        // 3. A failing host: the test reports failure
        s.server.reply("POST /upload", reply(500, "boom"));
        click(&mut s.client, &id("test-fileuploader"))?;
        wait_status(&mut s.client, "Test failed.")?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-CU-01a][F-CU-06][FS-09-10] test URL syntax overlay opens with the sample response and the Result URL template, evaluates live as either changes, and Close returns
/// Ported: $TS custom-uploader.test.ts:208
#[test]
fn the_url_syntax_overlay_opens_with_the_sample_response_and_the_result_url_template_evaluates_live_and_close_returns()
 {
    run_test(&APP, &options(), "custom_uploader", "syntax", |s| {
        let url = s.server.url();
        seed_library(&mut s.client, &[mock_uploader(&url, json!({ "URL": "" }))])?;
        open_window(&mut s.client)?;
        click(&mut s.client, &id("item-0"))?;
        click(&mut s.client, &id("tab-response"))?;
        click(&mut s.client, &id("test-syntax"))?;
        wait_node(&mut s.client, OVERLAY)?;
        // 1. Defaults: the sample JSON and {json:data.link} (an empty template uses the example)
        assert!(
            text(&mut s.client, &overlay_id("response"))?.contains("\"link\""),
            "the sample response holds the link"
        );
        assert_eq!(
            text(&mut s.client, &overlay_id("expression"))?,
            "{json:data.link}"
        );
        wait_text(
            &mut s.client,
            &overlay_id("result"),
            "https://example.com/image.png",
        )?;
        // 2. Live: a new expression, then a new response text
        fill(&mut s.client, &overlay_id("expression"), "{json:status}")?;
        wait_text(&mut s.client, &overlay_id("result"), "200")?;
        fill(&mut s.client, &overlay_id("response"), "{\"status\": 404}")?;
        wait_text(&mut s.client, &overlay_id("result"), "404")?;
        // 3. Close returns to the window; the template itself is untouched
        click(&mut s.client, &overlay_id("close"))?;
        wait_no_node(&mut s.client, OVERLAY)?;
        assert_eq!(text(&mut s.client, &id("result-url"))?, "");
        Ok(())
    })
    .unwrap();
}

/// Covers: [FS-09-07][FS-09-08][F-CU-01][F-CU-09][F-CU-11] imports .sxcu files by the picker; Export all writes them back and a re-import is equal
/// Ported: $TS custom-uploader.test.ts:233
#[test]
fn imports_sxcu_files_by_the_picker_export_all_writes_them_back_and_a_re_import_is_equal() {
    run_test(&APP, &options(), "custom_uploader", "import-export", |s| {
        seed_library(&mut s.client, &[])?;
        let folder = scratch(s, "round-trip");
        let sxcu = write_sxcu(
            &folder,
            "Round trip.sxcu",
            &json!({ "Version": "21.0.0", "Name": "Round trip", "DestinationType": "ImageUploader, FileUploader",
                "RequestMethod": "POST", "RequestURL": "https://rt.example.com/up", "Body": "MultipartFormData",
                "FileFormName": "f", "URL": "{json:url}" }),
        );
        open_window(&mut s.client)?;
        // 1. Import through the picker of [Import…] (answered with the file)
        pick_file(s, &sxcu)?;
        click(&mut s.client, &id("import"))?;
        wait_node(&mut s.client, &id("item-0"))?;
        wait_status(&mut s.client, "Imported 1 custom uploader(s).")?;
        // 2. Export all into a folder chosen by the (answered) folder dialog
        let out = folder.join("out");
        std::fs::create_dir_all(&out).expect("the out folder");
        pick_folder(s, &out)?;
        click(&mut s.client, &id("export-all"))?;
        wait_status(&mut s.client, "Exported 1 custom uploader(s).")?;
        assert_eq!(names_in(&out), vec!["Round trip.sxcu".to_owned()]);
        // 3. The written file holds the same uploader; fields with default values are omitted (ShouldSerialize*)
        let written: Value = serde_json::from_slice(&std::fs::read(out.join("Round trip.sxcu")).expect("the file"))
            .map_err(|e| e.to_string())?;
        assert_eq!(written["Name"], "Round trip");
        assert_eq!(written["DestinationType"], "ImageUploader, FileUploader");
        assert_eq!(written["RequestURL"], "https://rt.example.com/up");
        assert_eq!(written["FileFormName"], "f");
        assert_eq!(written["URL"], "{json:url}");
        assert!(written.get("Headers").is_none(), "Headers has its default value: {written}");
        assert!(
            written.get("ThumbnailURL").is_none(),
            "ThumbnailURL has its default value: {written}"
        );
        // 4. Re-importing gives an equal second item
        pick_file(s, &out.join("Round trip.sxcu"))?;
        click(&mut s.client, &id("import"))?;
        wait_node(&mut s.client, &id("item-1"))?;
        wait_for(Duration::from_secs(15), "two saved", || {
            (saved_list(&s.personal_folder)?.len() == 2).then_some(())
        })?;
        let saved = saved_list(&s.personal_folder).expect("the saved list");
        assert_eq!(saved[1], saved[0]);
        Ok(())
    })
    .unwrap();
}

/// Covers: [FS-09-07][FS-09-08][F-CU-01][F-CU-09][F-CU-11] an imported Authorization header goes to the secure store, not the JSON; exporting it warns before writing the credential
/// Ported: $TS custom-uploader.test.ts:262
#[test]
fn an_imported_authorization_header_goes_to_the_secure_store_not_the_json_exporting_it_warns_before_writing_the_credential()
 {
    run_test(&APP, &options(), "custom_uploader", "secrets", |s| {
        seed_library(&mut s.client, &[])?;
        let folder = scratch(s, "secret");
        let sxcu = write_sxcu(
            &folder,
            "Secret.sxcu",
            &json!({ "Version": "21.0.0", "Name": "Secret", "DestinationType": "ImageUploader",
                "RequestURL": "https://s.example.com/up", "Body": "MultipartFormData", "FileFormName": "f",
                "Headers": { "Authorization": "Bearer e2e-very-secret" } }),
        );
        open_window(&mut s.client)?;
        pick_file(s, &sxcu)?;
        click(&mut s.client, &id("import"))?;
        wait_node(&mut s.client, &id("item-0"))?;
        // 1. The saved JSON has a reference, never the value
        wait_saved(&s.personal_folder, &["s.example.com"])?;
        assert!(
            !uploaders_file(&s.personal_folder).contains("e2e-very-secret"),
            "the credential is in UploadersConfig.json"
        );
        // 2. Export all warns; Cancel writes nothing
        let out = folder.join("out");
        std::fs::create_dir_all(&out).expect("the out folder");
        click(&mut s.client, &id("export-all"))?;
        wait_node(&mut s.client, &id("secrets-dialog"))?;
        assert!(
            text(&mut s.client, &id("secrets-message"))?.contains("will contain credentials"),
            "the warning names the credentials"
        );
        click(&mut s.client, &id("secrets-cancel"))?;
        wait_no_node(&mut s.client, &id("secrets-dialog"))?;
        assert_eq!(names_in(&out), Vec::<String>::new());
        // 3. Continue writes the file with the credential inlined again
        pick_folder(s, &out)?;
        click(&mut s.client, &id("export-all"))?;
        click(&mut s.client, &id("secrets-continue"))?;
        wait_for(Duration::from_secs(15), "written", || {
            (names_in(&out).len() == 1).then_some(())
        })?;
        let written = std::fs::read_to_string(out.join("Secret.sxcu")).expect("the exported file");
        assert!(
            written.contains("Bearer e2e-very-secret"),
            "the exported file lacks the credential: {written}"
        );
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-DEST-06][FS-09-02][F-CU-06][F-UI-20] {select:…} asks through the parser select window: one button per option in a 'ShareX - Select' window; the clicked option goes into the request
/// Ported: $TS custom-uploader.test.ts:289
/// NOT VERIFIED: `resizable == false` of the window (no hook reports it)
#[test]
fn select_asks_through_the_parser_select_window_one_button_per_option_in_a_sharex_select_window_the_clicked_option_goes_into_the_request()
 {
    run_test(&APP, &options(), "custom_uploader", "select", |s| {
        let url = s.server.url();
        seed_library(
            &mut s.client,
            &[mock_uploader(
                &url,
                json!({ "RequestURL": format!("{url}/upload/{{select:alpha|beta|gamma}}") }),
            )],
        )?;
        s.server.reply(
            "POST /upload/beta",
            reply(200, "{\"link\":\"https://mock.example/beta.png\"}"),
        );
        upload_everything_to_custom(s)?;
        // The capture waits at the select window, so it is started without waiting for the queue
        start_capture(&mut s.client, "SaveImageToFile, UploadImageToHost")?;
        // 1. The window opens with the three options as buttons, titled as designed
        let dialog = wait_for_dialog(&mut s.client, "dialog", "s-dest-06")?;
        // The option buttons are `s-dest-06-<n>` (the head's tile is `s-dest-06-icon`); the tree lists nodes in no promised order, so
        // they are taken by their index
        let mut options: Vec<(usize, String)> = ids_with(&dialog, "s-dest-06-")
            .iter()
            .filter_map(|id| {
                Some((
                    id.strip_prefix("s-dest-06-")?.parse().ok()?,
                    text_of(&dialog, id)?,
                ))
            })
            .collect();
        options.sort();
        let buttons: Vec<String> = options.into_iter().map(|(_, text)| text).collect();
        assert_eq!(buttons, vec!["alpha", "beta", "gamma"]);
        let state = s.client.call("window.state", json!({ "viewport": "dialog" }))?;
        assert_eq!(state["title"], "ShareX - Select");
        assert!(
            state["width"].as_f64().unwrap_or(0.0) >= 200.0,
            "the window is {state}"
        );
        // 2. The chosen option is substituted into the request URL
        s.client
            .call("ui.clickId", json!({ "viewport": "dialog", "id": "s-dest-06-1" }))?;
        when_idle(&mut s.client)?;
        let urls: Vec<String> = s.server.received().into_iter().map(|r| r.url).collect();
        assert!(
            urls.contains(&"/upload/beta".to_owned()),
            "the request went to {urls:?}"
        );
        assert_eq!(last_task(s)?["phase"], "completed");
        Ok(())
    })
    .unwrap();
}

/// The folder and the file a launch of the app with `-CustomUploader <file>` opens: a file with two destination types.
fn opened_sxcu() -> (PathBuf, PathBuf) {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    // A folder no other launch of this process or another one uses
    let folder = std::env::temp_dir().join(format!(
        "sx-e2e-cu-opened-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::SeqCst)
    ));
    std::fs::create_dir_all(&folder).expect("the folder");
    let file = write_sxcu(
        &folder,
        "Opened.sxcu",
        &json!({ "Version": "21.0.0", "Name": "Opened", "DestinationType": "ImageUploader, URLShortener",
            "RequestURL": "https://o.example.com/up", "Body": "MultipartFormData", "FileFormName": "f" }),
    );
    (folder, file)
}

/// Launches a second app with `-CustomUploader <file>` and answers its question with the given button (`$TS` `openWith`): the
/// question is read from the message box (S-COM-01, the shell's `dialog` window) and the answer is its Yes, No or Cancel.
fn open_with(file: &Path, answer: &str) -> Result<(Session, String), String> {
    // 1. A file with two destination types, opened by a fresh launch
    let mut launch = options();
    launch.args = vec!["-CustomUploader".to_owned(), file.to_string_lossy().into_owned()];
    let mut app = Session::start(&launch)?;
    // 2. The S-COM-01 question is read and answered
    wait_for_dialog(&mut app.client, "dialog", "s-com-01-message")?;
    let question = text_of(&app.client.inspect("dialog")?, "s-com-01-message").unwrap_or_default();
    app.client.call(
        "ui.clickId",
        json!({ "viewport": "dialog", "id": format!("s-com-01-{answer}") }),
    )?;
    app.client.settle(Duration::from_secs(5))?;
    Ok((app, question))
}

/// Covers: [FS-09-13][F-CU-09][F-INT-09] opening a .sxcu from the OS: Yes adds it and makes it the active uploader for its types, switching the default destinations
/// Ported: $TS custom-uploader.test.ts:331
#[test]
fn opening_a_sxcu_from_the_os_yes_adds_it_and_makes_it_the_active_uploader_for_its_types_switching_the_default_destinations()
 {
    let (folder, file) = opened_sxcu();
    let result = open_with(&file, "yes");
    // The folder of the file goes whatever the outcome
    let outcome = result.and_then(|(mut app, question)| {
        // 1. The original's question names the destinations
        assert_eq!(
            question,
            "Would you like to set \"Opened\" as the active custom uploader for images/urls?"
        );
        // 2. Saved and selected; the default image destination is the custom uploader
        wait_saved(&app.personal_folder, &["o.example.com"])?;
        wait_for(Duration::from_secs(15), "default destination", || {
            // The file may not exist yet, or be between two saves: not there is the same as not saved yet
            let config = read_application_config(&app.personal_folder).ok()??;
            let text = config.to_string();
            text.contains("\"ImageDestination\":\"CustomImageUploader\"")
                .then_some(())
        })?;
        app.close();
        Ok(())
    });
    let _ = std::fs::remove_dir_all(folder);
    outcome.unwrap();
}

/// Covers: [FS-09-13][F-CU-09][F-INT-09] opening a .sxcu from the OS: No only adds it; Cancel imports nothing
/// Ported: $TS custom-uploader.test.ts:348
#[test]
fn opening_a_sxcu_from_the_os_no_only_adds_it_cancel_imports_nothing() {
    let (folder, file) = opened_sxcu();
    let outcome = open_with(&file, "no").and_then(|(mut added, _)| {
        // 1. No adds it
        wait_saved(&added.personal_folder, &["o.example.com"])?;
        added.close();
        // 2. Cancel imports nothing: the app is idle after the answer, and its library is still empty
        let (mut cancelled, _) = open_with(&file, "cancel")?;
        when_idle(&mut cancelled.client)?;
        let library = trigger_job(&mut cancelled.client, "upload.custom.library", json!({}))?;
        assert_eq!(
            library["items"],
            json!([]),
            "a cancelled import added an uploader"
        );
        assert!(
            !uploaders_file(&cancelled.personal_folder).contains("o.example.com"),
            "a cancelled import was saved"
        );
        cancelled.close();
        Ok(())
    });
    let _ = std::fs::remove_dir_all(folder);
    outcome.unwrap();
}

/// Launches a second app with `-CustomUploader <file>` for a file the import refuses and returns the app with the `dialog`
/// window as it shows (the reason is an error message box with only OK, never the S-COM-01 question).
fn open_refused(file: &Path) -> Result<(Session, Value), String> {
    let mut launch = options();
    launch.args = vec!["-CustomUploader".to_owned(), file.to_string_lossy().into_owned()];
    let mut app = Session::start(&launch)?;
    // The reason is drawn in the message box of the shell
    let dialog = wait_for_dialog(&mut app.client, "dialog", "s-com-01-message")?;
    Ok((app, dialog))
}

/// Covers: [FS-09-13][F-CU-09][F-INT-09] opening a .sxcu that cannot be read or is not a supported uploader asks nothing, imports nothing and shows the reason as an error
/// Ported: $TS intent-handlers.ts `import-custom-uploader` (`deps.error("The custom uploader file could not be read.")`, a refused file shows `result.message`)
#[test]
fn opening_a_sxcu_from_the_os_that_cannot_be_read_or_is_not_supported_asks_nothing_and_shows_the_reason() {
    let (folder, _) = opened_sxcu();
    // A file that does not exist, and a 12.x file that the original refuses with its own message
    let missing = folder.join("Missing.sxcu");
    let old = write_sxcu(
        &folder,
        "Old.sxcu",
        &json!({ "Version": "12.0.0", "Name": "Mine", "DestinationType": "ImageUploader",
            "RequestURL": "https://o.example.com/up", "Body": "MultipartFormData", "FileFormName": "f" }),
    );
    let cases = [
        (missing, "The custom uploader file could not be read."),
        (old, "Unsupported custom uploader: Mine"),
    ];
    let outcome = cases.iter().try_for_each(|(file, reason)| {
        let (mut app, dialog) = open_refused(file)?;
        // 1. The reason is shown as is, with only OK: no Yes, No or Cancel question
        assert_eq!(text_of(&dialog, "s-com-01-message").as_deref(), Some(*reason));
        // (the tree lists the icon tile after the buttons, so the ids are compared sorted)
        let mut shown = ids_with(&dialog, "s-com-01-");
        shown.sort();
        assert_eq!(shown, ["s-com-01-icon", "s-com-01-message", "s-com-01-ok"]);
        // 2. OK closes it, and nothing was imported or saved
        app.client
            .call("ui.clickId", json!({ "viewport": "dialog", "id": "s-com-01-ok" }))?;
        when_idle(&mut app.client)?;
        let library = trigger_job(&mut app.client, "upload.custom.library", json!({}))?;
        assert_eq!(library["items"], json!([]), "a refused file added an uploader");
        assert!(
            !uploaders_file(&app.personal_folder).contains("o.example.com"),
            "a refused file was saved"
        );
        app.close();
        Ok::<(), String>(())
    });
    let _ = std::fs::remove_dir_all(folder);
    outcome.unwrap();
}

/// Covers: [FS-09-01][FS-09-03][FS-09-05][F-CU-04][F-CU-07] multipart image: the file goes as the form name, {filename} is URL-encoded in the URL only, parameters and arguments are sent
/// Ported: $TS custom-uploader.test.ts:398
#[test]
fn multipart_image_the_file_goes_as_the_form_name_filename_is_url_encoded_in_the_url_only_parameters_and_arguments_are_sent()
 {
    run_test(&APP, &options(), "custom_uploader", "shape-multipart", |s| {
        let url = s.server.url();
        // Every type uploads to the custom uploader of the list
        upload_everything_to_custom(s)?;
        seed_library(
            &mut s.client,
            &[mock_uploader(
                &url,
                json!({ "RequestURL": format!("{url}/shape/{{filename}}"), "Parameters": { "b": "two words" },
                    "Arguments": { "note": "name={filename}" } }),
            )],
        )?;
        s.server.reply(
            "POST /shape/*",
            reply(200, "{\"link\":\"https://mock.example/shape.png\"}"),
        );
        capture_and_upload(s)?;
        let request = requests_to(s, "/shape/")
            .into_iter()
            .next()
            .expect("a request to /shape/");
        let file_name = file_name_of(&last_task(s)?);
        // 1. URL mode: the file name is encoded in the path; the parameter is a query value
        assert_eq!(file_name, "Screen shot.png");
        let path = request.url.split('?').next().unwrap_or_default();
        assert_eq!(path, "/shape/Screen%20shot.png");
        assert_eq!(path, format!("/shape/{}", encode_uri_component(&file_name)));
        assert_eq!(query_value(&request.url, "b").as_deref(), Some("two words"));
        // 2. The multipart body: the file under "file" and the argument with the plain (not encoded) name
        let body = String::from_utf8_lossy(&request.body).into_owned();
        assert!(
            body.contains("name=\"file\"; filename=\"Screen shot.png\""),
            "the file part is missing: {body:.300}"
        );
        assert!(
            body.contains("name=\"note\"\r\n\r\nname=Screen shot.png"),
            "the argument is missing: {body:.300}"
        );
        Ok(())
    })
    .unwrap();
}

/// Covers: [FS-09-01][FS-09-03][FS-09-05][F-CU-04][F-CU-07] form text, JSON URL shortener and binary file bodies have their content types and payloads
/// Ported: $TS custom-uploader.test.ts:415
#[test]
fn form_text_json_url_shortener_and_binary_file_bodies_have_their_content_types_and_payloads() {
    run_test(&APP, &options(), "custom_uploader", "shape-bodies", |s| {
        let url = s.server.url();
        upload_everything_to_custom(s)?;
        seed_library(
            &mut s.client,
            &[
                mock_uploader(
                    &url,
                    json!({ "Name": "Form text", "DestinationType": "TextUploader", "RequestURL": format!("{url}/form"),
                        "Body": "FormURLEncoded", "Arguments": { "text": "{input}" } }),
                ),
                mock_uploader(
                    &url,
                    json!({ "Name": "JSON shortener", "DestinationType": "URLShortener", "RequestURL": format!("{url}/json"),
                        "Body": "JSON", "Data": "{\"long\":\"{input}\"}" }),
                ),
                mock_uploader(
                    &url,
                    json!({ "Name": "Binary file", "DestinationType": "FileUploader", "RequestURL": format!("{url}/binary"),
                        "Body": "Binary" }),
                ),
            ],
        )?;
        // The text uploader is the first, the shortener the second and the file uploader the third
        trigger_job(
            &mut s.client,
            "settings.set",
            json!({ "section": "uploaders", "path": "CustomURLShortenerSelected", "value": 1 }),
        )?;
        trigger_job(
            &mut s.client,
            "settings.set",
            json!({ "section": "uploaders", "path": "CustomFileUploaderSelected", "value": 2 }),
        )?;
        // 1. Form text: application/x-www-form-urlencoded with the text argument
        run_clipboard_job(s, "ClipboardUpload", "form & text")?;
        wait_for_request(s, "/form")?;
        let form = requests_to(s, "/form").remove(0);
        assert!(
            form.headers
                .get("content-type")
                .is_some_and(|t| t.contains("application/x-www-form-urlencoded")),
            "the form's headers are {:?}",
            form.headers
        );
        assert_eq!(
            query_value(&format!("?{}", String::from_utf8_lossy(&form.body)), "text").as_deref(),
            Some("form & text")
        );
        // 2. Binary file: the raw bytes with the file's MIME type (a text extension would go to the text destination)
        let folder = scratch(s, "binary");
        let file = folder.join("data.zip");
        std::fs::write(&file, "raw file bytes").expect("the file");
        trigger_job(
            &mut s.client,
            "jobs.run",
            json!({ "job": "FileUpload", "file": file.to_string_lossy() }),
        )?;
        when_idle(&mut s.client)?;
        let binary = requests_to(s, "/binary").into_iter().next().expect("a request to /binary");
        assert!(
            binary
                .headers
                .get("content-type")
                .is_some_and(|t| t.contains("application/zip")),
            "the binary request's headers are {:?}",
            binary.headers
        );
        assert_eq!(String::from_utf8_lossy(&binary.body), "raw file bytes");
        // 3. JSON shortener: the long URL inside valid JSON. The URL is given to the job (`$TS` reads it from the dialog, step 4),
        // so the body is checked whatever the dialog does
        trigger_job(
            &mut s.client,
            "jobs.run",
            json!({ "job": "ShortenURL", "file": "https://example.com/a?b=c" }),
        )?;
        wait_for_request(s, "/json")?;
        when_idle(&mut s.client)?;
        let json_request = requests_to(s, "/json").remove(0);
        assert!(
            json_request
                .headers
                .get("content-type")
                .is_some_and(|t| t.contains("application/json")),
            "the JSON request's headers are {:?}",
            json_request.headers
        );
        let sent: Value = serde_json::from_slice(&json_request.body).map_err(|e| e.to_string())?;
        assert_eq!(sent, json!({ "long": "https://example.com/a?b=c" }));
        // 4. The job asks for the URL first (prefilled from the clipboard); Shorten sends it (flow 08 section 5: `ShortenURL` job -> dialog)
        s.client.call(
            "platform.fake.clipboard.write",
            json!({ "text": "https://example.com/a?b=c" }),
        )?;
        trigger_job(&mut s.client, "jobs.run", json!({ "job": "ShortenURL" }))?;
        let prompt = wait_for_dialog(&mut s.client, "url-upload", "s-upl-url-submit")?;
        assert_eq!(
            text_of(&prompt, "s-upl-url-input").as_deref(),
            Some("https://example.com/a?b=c")
        );
        s.client.call(
            "ui.clickId",
            json!({ "viewport": "url-upload", "id": "s-upl-url-submit" }),
        )?;
        wait_for(Duration::from_secs(20), "the second JSON request", || {
            (requests_to(s, "/json").len() == 2).then_some(())
        })?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [FS-09-01][FS-09-03][FS-09-05][F-CU-04][F-CU-07] Data bodies: {input} is JSON-escaped in a JSON body and XML-escaped in an XML body; other {…} stays text
/// Ported: $TS custom-uploader.test.ts:450
#[test]
fn data_bodies_input_is_json_escaped_in_a_json_body_and_xml_escaped_in_an_xml_body_other_braces_stay_text() {
    run_test(&APP, &options(), "custom_uploader", "shape-data", |s| {
        let url = s.server.url();
        upload_everything_to_custom(s)?;
        seed_library(
            &mut s.client,
            &[
                mock_uploader(
                    &url,
                    json!({ "Name": "JSON text", "DestinationType": "TextUploader", "RequestURL": format!("{url}/data-json"),
                        "Body": "JSON", "Data": "{\"text\":\"{input}\",\"other\":\"{json:x}\"}" }),
                ),
                mock_uploader(
                    &url,
                    json!({ "Name": "XML text", "DestinationType": "TextUploader", "RequestURL": format!("{url}/data-xml"),
                        "Body": "XML", "Data": "<r><t>{input}</t></r>" }),
                ),
            ],
        )?;
        let tricky = "He said \"hi\" <b> & left";
        // 1. JSON: the body parses and carries the text unchanged
        run_clipboard_job(s, "ClipboardUpload", tricky)?;
        let parsed: Value = serde_json::from_slice(&requests_to(s, "/data-json").remove(0).body)
            .map_err(|e| e.to_string())?;
        assert_eq!(parsed, json!({ "text": tricky, "other": "{json:x}" }));
        // 2. XML: the markup characters are escaped
        trigger_job(
            &mut s.client,
            "settings.set",
            json!({ "section": "uploaders", "path": "CustomTextUploaderSelected", "value": 1 }),
        )?;
        run_clipboard_job(s, "ClipboardUpload", tricky)?;
        let xml = String::from_utf8_lossy(&requests_to(s, "/data-xml").remove(0).body).into_owned();
        assert!(xml.contains("&lt;b&gt;"), "the markup is not escaped: {xml}");
        assert!(xml.contains("&amp;"), "the ampersand is not escaped: {xml}");
        assert!(!xml.contains("<b>"), "the markup came through: {xml}");
        Ok(())
    })
    .unwrap();
}

/// Covers: [FS-09-04][FS-09-11][F-CU-08] an image multipart without a form name fails before sending; a text multipart without one sends only its arguments
/// Ported: $TS custom-uploader.test.ts:478
#[test]
fn an_image_multipart_without_a_form_name_fails_before_sending_a_text_multipart_without_one_sends_only_its_arguments()
 {
    run_test(&APP, &options(), "custom_uploader", "no-form-name", |s| {
        let url = s.server.url();
        upload_everything_to_custom(s)?;
        seed_library(
            &mut s.client,
            &[
                mock_uploader(
                    &url,
                    json!({ "Name": "No form image", "RequestURL": format!("{url}/noform-image"), "FileFormName": "" }),
                ),
                mock_uploader(
                    &url,
                    json!({ "Name": "No form text", "DestinationType": "TextUploader", "RequestURL": format!("{url}/noform-text"),
                        "FileFormName": "", "Arguments": { "kind": "text" } }),
                ),
            ],
        )?;
        trigger_job(
            &mut s.client,
            "settings.set",
            json!({ "section": "uploaders", "path": "CustomTextUploaderSelected", "value": 1 }),
        )?;
        // 1. The image task fails and nothing reached the host; the capture is kept
        capture_and_upload(s)?;
        let failed = last_task(s)?;
        assert_eq!(failed["phase"], "failed");
        assert!(requests_to(s, "/noform-image").is_empty(), "the host got a request");
        assert!(
            Path::new(failed["filePath"].as_str().unwrap_or_default()).exists(),
            "the capture is gone: {failed}"
        );
        // 2. The text task sends a multipart body with the argument and no file part
        run_clipboard_job(s, "ClipboardUpload", "text without a form name")?;
        let body = String::from_utf8_lossy(&requests_to(s, "/noform-text").remove(0).body).into_owned();
        assert!(body.contains("name=\"kind\""), "the argument is missing: {body}");
        assert!(!body.contains("filename="), "a file part was sent: {body}");
        assert!(
            !body.contains("text without a form name"),
            "the text was sent as a file: {body}"
        );
        Ok(())
    })
    .unwrap();
}

/// Covers: [FS-09-04][FS-09-11][F-CU-08] an empty URL template uses the body; an error message template maps the error; a body that is not JSON says so
/// Ported: $TS custom-uploader.test.ts:500
#[test]
fn an_empty_url_template_uses_the_body_an_error_message_template_maps_the_error_a_body_that_is_not_json_says_so()
 {
    run_test(&APP, &options(), "custom_uploader", "response-mapping", |s| {
        let url = s.server.url();
        upload_everything_to_custom(s)?;
        seed_library(
            &mut s.client,
            &[
                mock_uploader(&url, json!({ "Name": "Plain", "RequestURL": format!("{url}/plain"), "URL": "" })),
                mock_uploader(
                    &url,
                    json!({ "Name": "Error", "RequestURL": format!("{url}/error"), "ErrorMessage": "{json:error.message}" }),
                ),
                mock_uploader(&url, json!({ "Name": "Not JSON", "RequestURL": format!("{url}/notjson") })),
            ],
        )?;
        s.server
            .reply("POST /plain", reply(200, "https://mock.example/plain.png"));
        s.server.reply(
            "POST /error",
            reply(400, "{\"error\":{\"message\":\"Quota exceeded\"}}"),
        );
        s.server.reply("POST /notjson", reply(200, "<html>not json</html>"));
        // 1. Empty URL template: the response body is the URL (on the clipboard)
        capture_and_upload(s)?;
        wait_for(Duration::from_secs(10), "body as URL", || {
            (read_clipboard(&mut s.client).ok()?.text.as_deref()
                == Some("https://mock.example/plain.png"))
            .then_some(())
        })?;
        // 2. The error template's text is the task's error
        trigger_job(
            &mut s.client,
            "settings.set",
            json!({ "section": "uploaders", "path": "CustomImageUploaderSelected", "value": 1 }),
        )?;
        capture_and_upload(s)?;
        assert_eq!(last_task(s)?["phase"], "failed");
        let error = response_texts_of_last_task(s)?;
        assert!(error.contains("Quota exceeded"), "the response window says {error:?}");
        // 3. A body that is not JSON for a {json:…} template: the "Invalid JSON response" message
        trigger_job(
            &mut s.client,
            "settings.set",
            json!({ "section": "uploaders", "path": "CustomImageUploaderSelected", "value": 2 }),
        )?;
        capture_and_upload(s)?;
        let error = response_texts_of_last_task(s)?;
        assert!(
            error.contains("Invalid JSON response from"),
            "the response window says {error:?}"
        );
        Ok(())
    })
    .unwrap();
}

/// Covers: [FS-09-06][FS-09-12][F-CU-10] importing old files: a query string moves into Parameters; a 13.x file's $…$ syntax is migrated and uploads; a 12.3.1 file is refused
/// Ported: $TS custom-uploader.test.ts:534
/// Deviation of the harness: the picker fake answers one file, so the two files that `$TS` hands to one `setInputFiles` are imported by
/// two picks, in the same order
#[test]
fn importing_old_files_a_query_string_moves_into_parameters_a_13x_files_dollar_syntax_is_migrated_and_uploads_a_1231_file_is_refused()
 {
    run_test(&APP, &options(), "custom_uploader", "old-files", |s| {
        let url = s.server.url();
        seed_library(&mut s.client, &[])?;
        upload_everything_to_custom(s)?;
        s.server
            .reply("POST /q*", reply(200, "{\"link\":\"https://mock.example/q.png\"}"));
        s.server
            .reply("POST /old", reply(200, "{\"link\":\"https://mock.example/old.png\"}"));
        let folder = scratch(s, "old-files");
        let query = write_sxcu(
            &folder,
            "Query.sxcu",
            &json!({ "Version": "15.0.0", "Name": "Query", "DestinationType": "ImageUploader", "RequestMethod": "POST",
                "RequestURL": format!("{url}/q?a=1&b=2"), "Parameters": { "b": "kept" }, "Body": "MultipartFormData",
                "FileFormName": "file", "URL": "{json:link}" }),
        );
        let old = write_sxcu(
            &folder,
            "Old.sxcu",
            &json!({ "Version": "13.1.0", "Name": "Old", "DestinationType": "ImageUploader", "RequestMethod": "POST",
                "RequestURL": format!("{url}/old"), "Body": "MultipartFormData", "FileFormName": "file", "URL": "$json:link$" }),
        );
        let ancient = write_sxcu(
            &folder,
            "Ancient.sxcu",
            &json!({ "Version": "12.3.1", "Name": "Ancient", "DestinationType": "ImageUploader",
                "RequestURL": format!("{url}/ancient"), "Body": "MultipartFormData", "FileFormName": "file" }),
        );
        open_window(&mut s.client)?;
        // 1. The 12.3.1 file alone: refused with the message, nothing added
        pick_file(s, &ancient)?;
        click(&mut s.client, &id("import"))?;
        wait_text_with(&mut s.client, &id("status"), "says it is unsupported", |t| {
            t.contains("Unsupported custom uploader")
        })?;
        assert!(node(&tree(&mut s.client)?, &id("item-0")).is_none(), "the refused file was added");
        // 2. The other two import
        pick_file(s, &query)?;
        click(&mut s.client, &id("import"))?;
        wait_node(&mut s.client, &id("item-0"))?;
        pick_file(s, &old)?;
        click(&mut s.client, &id("import"))?;
        wait_node(&mut s.client, &id("item-1"))?;
        // 3. The query uploader: one query string, the URL's "a" added, the existing "b" kept
        capture_and_upload(s)?;
        let sent = requests_to(s, "/q").remove(0).url;
        assert_eq!(sent.split('?').count(), 2, "more than one query string: {sent}");
        assert_eq!(
            (query_value(&sent, "a"), query_value(&sent, "b")),
            (Some("1".to_owned()), Some("kept".to_owned()))
        );
        // 4. The migrated 13.x uploader reads {json:link}: its URL lands on the clipboard
        trigger_job(
            &mut s.client,
            "settings.set",
            json!({ "section": "uploaders", "path": "CustomImageUploaderSelected", "value": 1 }),
        )?;
        capture_and_upload(s)?;
        wait_for(Duration::from_secs(10), "migrated URL", || {
            (read_clipboard(&mut s.client).ok()?.text.as_deref()
                == Some("https://mock.example/old.png"))
            .then_some(())
        })?;
        Ok(())
    })
    .unwrap();
}
