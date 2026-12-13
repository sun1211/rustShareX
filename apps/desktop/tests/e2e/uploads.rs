//! E2E: a capture whose after-capture tasks upload goes through the real engine to the (mock) host, and the URL reaches
//! the clipboard and the history. Ported from `$TS apps/desktop/e2e/uploads.test.ts`.
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::harness::{screenshot_files, trigger_job, wait_for, when_idle};
use sx_e2e_client::mock_http::MockReply;
use sx_e2e_client::pipeline::{configure_pipeline, read_clipboard};
use sx_e2e_client::session::{FileSession, SessionOptions, run_test};

static APP: FileSession = OnceLock::new();

/// The custom uploader that posts the file to the (rewritten) host.
fn uploaders_document() -> String {
    let list = json!([{
        "Version": "17.0.0", "Name": "e2e", "DestinationType": "ImageUploader, TextUploader, FileUploader",
        "RequestMethod": "POST", "RequestURL": "https://uploads.example.test/upload",
        "Headers": { "Authorization": "Bearer test-token" },
        "Body": "MultipartFormData", "FileFormName": "file", "URL": "{json:link}"
    }]);
    json!({
        "CustomUploadersList": list,
        "CustomImageUploaderSelected": 0, "CustomTextUploaderSelected": 0, "CustomFileUploaderSelected": 0
    })
    .to_string()
}

/// The app with the one-display screen, the custom uploader and the provider mock.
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
        seed: vec![("UploadersConfig.json".to_owned(), uploaders_document())],
        mock_providers: true,
        ..SessionOptions::default()
    }
}

/// Covers: [F-UP-01][F-UP-02] a capture uploads to the custom host, copies the URL and records it in the history
#[test]
fn a_capture_uploads_and_the_url_reaches_clipboard_and_history() {
    run_test(&APP, &options(), "uploads", "upload", |s| {
        when_idle(&mut s.client)?;
        s.server.reply(
            "POST /__host/uploads.example.test/upload",
            MockReply {
                body: br#"{"link":"https://cdn.example.test/a.png"}"#.to_vec(),
                ..MockReply::default()
            },
        );
        // 1. Save then upload, with the URL copied after the upload
        configure_pipeline(
            &mut s.client,
            &s.personal_folder,
            &json!({ "afterCapture": (1 << 8) | (1 << 20) }),
        )?;
        trigger_job(
            &mut s.client,
            "tasks.configure_upload",
            json!({ "imageDestination": "CustomImageUploader", "afterUpload": 8 }),
        )?;
        // 2. A fullscreen capture whose job names the tasks, as in the original's test
        trigger_job(
            &mut s.client,
            "capture.fullscreen",
            json!({ "settings": { "UseDefaultAfterCaptureJob": false,
                "AfterCaptureJob": "SaveImageToFile, UploadImageToHost, CopyURLToClipboard" } }),
        )?;
        let clipboard = wait_for(Duration::from_secs(20), "the URL on the clipboard", || {
            read_clipboard(&mut s.client)
                .ok()
                .filter(|c| c.text.as_deref() == Some("https://cdn.example.test/a.png"))
        })?;
        when_idle(&mut s.client)?;
        // 3. The host got an authorised multipart POST with a PNG
        let posts: Vec<_> = s
            .server
            .received()
            .into_iter()
            .filter(|r| r.method == "POST")
            .collect();
        assert_eq!(posts.len(), 1, "one upload expected");
        assert_eq!(
            posts[0].headers.get("authorization").map(String::as_str),
            Some("Bearer test-token")
        );
        assert!(
            posts[0]
                .headers
                .get("content-type")
                .is_some_and(|c| c.starts_with("multipart/form-data")),
            "not multipart"
        );
        assert!(
            posts[0].body.windows(4).any(|w| w == b"\x89PNG"),
            "no PNG in the body"
        );
        // 4. The file is kept, and the clipboard holds the URL
        assert_eq!(screenshot_files(&s.personal_folder).len(), 1);
        assert_eq!(clipboard.text.as_deref(), Some("https://cdn.example.test/a.png"));
        // 5. The history counted the finished task
        wait_for(Duration::from_secs(15), "the history entry", || {
            let state = s.client.call("state.inspect", json!({})).ok()?;
            let slice = &state["slices"]["sx_feature_history::state::HistoryState"];
            (slice["added"].as_u64().unwrap_or(0) >= 1).then_some(())
        })?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-UP-03] a host that answers 500 fails the upload, nothing is copied and the saved file stays
#[test]
fn a_failing_upload_keeps_the_file_and_copies_nothing() {
    run_test(&APP, &options(), "uploads", "failure", |s| {
        when_idle(&mut s.client)?;
        s.server.reply(
            "POST /__host/uploads.example.test/upload",
            MockReply {
                status: 500,
                ..MockReply::default()
            },
        );
        configure_pipeline(
            &mut s.client,
            &s.personal_folder,
            &json!({ "afterCapture": (1 << 8) | (1 << 20) }),
        )?;
        trigger_job(
            &mut s.client,
            "tasks.configure_upload",
            json!({ "imageDestination": "CustomImageUploader", "afterUpload": 8, "maxUploadFailRetry": 1 }),
        )?;
        trigger_job(
            &mut s.client,
            "capture.fullscreen",
            json!({ "settings": { "UseDefaultAfterCaptureJob": false,
                "AfterCaptureJob": "SaveImageToFile, UploadImageToHost, CopyURLToClipboard" } }),
        )?;
        wait_for(Duration::from_secs(20), "the upload attempt", || {
            s.server
                .received()
                .iter()
                .any(|r| r.method == "POST")
                .then_some(())
        })?;
        when_idle(&mut s.client)?;
        // The file stays and no URL was copied
        assert_eq!(screenshot_files(&s.personal_folder).len(), 1);
        assert!(read_clipboard(&mut s.client)?.text.is_none());
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-UP-07][S-UPL-01] the clipboard upload window previews the text on the clipboard
#[test]
fn the_clipboard_upload_window_previews_the_clipboard_text() {
    run_test(&APP, &options(), "uploads", "clipboard_window", |s| {
        when_idle(&mut s.client)?;
        // 1. Text on the fake clipboard, then the job that opens the window
        s.client.call(
            "platform.fake.clipboard.write",
            json!({ "text": "hello from the clipboard" }),
        )?;
        trigger_job(
            &mut s.client,
            "jobs.run",
            json!({ "job": "ClipboardUploadWithContentViewer" }),
        )?;
        // 2. The preview node shows that text
        let shown = wait_for(Duration::from_secs(20), "the clipboard preview", || {
            let tree = s.client.inspect("clipboard-upload").ok()?;
            let nodes = tree["nodes"].as_array()?.clone();
            let node = nodes
                .iter()
                .find(|n| n["id"].as_str() == Some("s-upl-clipboard-preview-text"))?;
            node["value"]
                .as_str()
                .or_else(|| node["label"].as_str())
                .map(str::to_owned)
        })?;
        assert!(shown.contains("hello from the clipboard"), "preview: {shown}");
        Ok(())
    })
    .unwrap();
}

/// Opens the window of `viewport` through `job` and waits for the node `id` to be drawn.
fn open_window_node(
    s: &mut sx_e2e_client::session::Session,
    job: &str,
    viewport: &str,
    id: &str,
) -> Result<(), String> {
    // Run the job, then wait until the node is drawn
    when_idle(&mut s.client)?;
    trigger_job(&mut s.client, "jobs.run", json!({ "job": job }))?;
    wait_for(Duration::from_secs(20), id, || {
        let tree = s.client.inspect(viewport).ok()?;
        tree["nodes"]
            .as_array()?
            .iter()
            .find(|n| n["id"].as_str() == Some(id))
            .map(|_| ())
    })
}

/// Covers: [F-UP-13] the upload URL job without a URL asks for one in its own window
#[test]
fn the_url_upload_job_without_a_url_opens_the_url_window() {
    run_test(&APP, &options(), "uploads", "url_window", |s| {
        open_window_node(s, "UploadURL", "url-upload", "s-upl-url-input")
    })
    .unwrap();
}

/// The text in the URL field of the `url-upload` window once it is drawn (an empty field has no text).
fn url_field_text(s: &mut sx_e2e_client::session::Session) -> Result<String, String> {
    // Wait until the field is drawn, then read its value
    wait_for(Duration::from_secs(20), "the URL field", || {
        let tree = s.client.inspect("url-upload").ok()?;
        let node = tree["nodes"]
            .as_array()?
            .iter()
            .find(|n| n["id"].as_str() == Some("s-upl-url-input"))?
            .clone();
        // A field without text publishes no value
        Some(node["value"].as_str().unwrap_or_default().to_owned())
    })
}

/// Answers the open URL window with Cancel and waits until it is gone, so the next job opens a window of its own.
fn cancel_url_window(s: &mut sx_e2e_client::session::Session) -> Result<(), String> {
    s.client.call(
        "ui.clickId",
        json!({ "id": "s-upl-url-cancel", "viewport": "url-upload" }),
    )?;
    wait_for(Duration::from_secs(20), "the window to close", || {
        (!has_node(s, "url-upload", "s-upl-url-input")).then_some(())
    })?;
    when_idle(&mut s.client)
}

/// Starts a case from a URL window that was answered once: an earlier case may have left the window closed by the app
/// reset instead of an answer, and the window then keeps that case's text (the bug of the case below).
fn answer_a_url_window_once(s: &mut sx_e2e_client::session::Session) -> Result<(), String> {
    when_idle(&mut s.client)?;
    trigger_job(&mut s.client, "jobs.run", json!({ "job": "UploadURL" }))?;
    url_field_text(s)?;
    cancel_url_window(s)
}

/// Covers: [F-UP-13] the upload URL job without a URL opens the window prefilled with the clipboard URL; a clipboard that is no URL leaves it empty
/// Ported: $TS upload-tasks-service.ts `uploadUrlDialog` (`askUploadUrl({ purpose, initial: await clipboardUrl() })`)
#[test]
fn the_url_upload_window_is_prefilled_with_a_clipboard_url_and_empty_for_other_text() {
    run_test(&APP, &options(), "uploads", "url_prefill", |s| {
        answer_a_url_window_once(s)?;
        // 1. A URL on the fake clipboard: the window opens with it in the field
        s.client.call(
            "platform.fake.clipboard.write",
            json!({ "text": "https://example.com/a.png" }),
        )?;
        trigger_job(&mut s.client, "jobs.run", json!({ "job": "UploadURL" }))?;
        assert_eq!(url_field_text(s)?, "https://example.com/a.png");
        // 2. Cancel closes the window, so the next opening starts fresh
        cancel_url_window(s)?;
        // 3. Boundary: clipboard text that is no URL opens the window with an empty field
        s.client
            .call("platform.fake.clipboard.write", json!({ "text": "not a url" }))?;
        trigger_job(&mut s.client, "jobs.run", json!({ "job": "UploadURL" }))?;
        assert_eq!(url_field_text(s)?, "");
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-UP-13][F-UP-17] a URL job that opens while the URL window is open prefills it with the clipboard URL of that moment
/// Ported: $TS upload-tasks-service.ts `shortenUrlDialog` (every opening asks `askUploadUrl({ initial: await clipboardUrl() })`)
/// Was red until fixed: `UrlUploadWindow` (features/domain/tasks/src/ui/upload_shell.rs) seeded its field once and only
/// forgot that when the window itself answered, so a prompt that replaced the open one (or an app reset) kept the old text.
#[test]
fn a_url_job_that_replaces_the_open_url_window_prefills_it_with_the_current_clipboard_url() {
    run_test(&APP, &options(), "uploads", "url_replace", |s| {
        answer_a_url_window_once(s)?;
        // 1. The first URL on the clipboard: the upload window shows it
        s.client.call(
            "platform.fake.clipboard.write",
            json!({ "text": "https://example.com/first.png" }),
        )?;
        trigger_job(&mut s.client, "jobs.run", json!({ "job": "UploadURL" }))?;
        assert_eq!(url_field_text(s)?, "https://example.com/first.png");
        // 2. Another URL on the clipboard and the shorten job while that window is open: its prompt replaces the first
        s.client.call(
            "platform.fake.clipboard.write",
            json!({ "text": "https://example.com/second.png" }),
        )?;
        trigger_job(&mut s.client, "jobs.run", json!({ "job": "ShortenURL" }))?;
        when_idle(&mut s.client)?;
        // 3. The window shows the second URL, not the first one
        assert_eq!(url_field_text(s)?, "https://example.com/second.png");
        cancel_url_window(s)?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-UP-15] the upload text job without text asks for it in its own window
#[test]
fn the_text_upload_job_without_text_opens_the_text_window() {
    run_test(&APP, &options(), "uploads", "text_window", |s| {
        open_window_node(s, "UploadText", "text-upload", "s-upl-text-input")
    })
    .unwrap();
}

/// Whether the viewport draws the node `id`.
fn has_node(s: &mut sx_e2e_client::session::Session, viewport: &str, id: &str) -> bool {
    s.client
        .inspect(viewport)
        .ok()
        .and_then(|t| {
            t["nodes"]
                .as_array()
                .map(|n| n.iter().any(|x| x["id"].as_str() == Some(id)))
        })
        .unwrap_or(false)
}

/// Covers: [S-UPL-01][F-UP-11] Upload in the clipboard window sends the clipboard text to the text host
#[test]
fn upload_in_the_clipboard_window_sends_the_text() {
    run_test(&APP, &options(), "uploads", "clipboard_upload", |s| {
        when_idle(&mut s.client)?;
        s.server.reply(
            "POST /__host/uploads.example.test/upload",
            MockReply {
                body: br#"{"link":"https://cdn.example.test/t.txt"}"#.to_vec(),
                ..MockReply::default()
            },
        );
        // 1. A text destination, text on the clipboard and the window open
        trigger_job(
            &mut s.client,
            "tasks.configure_upload",
            json!({ "textDestination": "CustomTextUploader", "afterUpload": 8 }),
        )?;
        s.client.call(
            "platform.fake.clipboard.write",
            json!({ "text": "hello clipboard" }),
        )?;
        trigger_job(
            &mut s.client,
            "jobs.run",
            json!({ "job": "ClipboardUploadWithContentViewer" }),
        )?;
        wait_for(Duration::from_secs(20), "the upload button", || {
            has_node(s, "clipboard-upload", "s-upl-clipboard-upload").then_some(())
        })?;
        // 2. Upload sends the text to the host
        s.client.call(
            "ui.clickId",
            json!({ "id": "s-upl-clipboard-upload", "viewport": "clipboard-upload" }),
        )?;
        wait_for(Duration::from_secs(20), "the text POST", || {
            s.server
                .received()
                .into_iter()
                .find(|r| r.method == "POST" && r.body.windows(15).any(|w| w == b"hello clipboard"))
        })?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-UPL-03][F-UP-17] the shorten URL window opens when the clipboard holds no URL and offers Shorten
#[test]
fn the_shorten_url_window_opens_when_the_clipboard_holds_no_url() {
    run_test(&APP, &options(), "uploads", "shorten_window", |s| {
        when_idle(&mut s.client)?;
        // 1. Nothing to shorten on the clipboard: the window asks for the URL
        s.client.call("platform.fake.clipboard.write", json!({}))?;
        trigger_job(&mut s.client, "jobs.run", json!({ "job": "ShortenURL" }))?;
        wait_for(Duration::from_secs(20), "the url box", || {
            has_node(s, "url-upload", "s-upl-url-input").then_some(())
        })?;
        // 2. The submit button is drawn
        assert!(has_node(s, "url-upload", "s-upl-url-submit"), "no submit button");
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-DEST-05][F-TASK-27] the response window shows the host's answer for a finished upload
#[test]
fn the_response_window_shows_the_host_answer_of_a_finished_upload() {
    run_test(&APP, &options(), "uploads", "response_window", |s| {
        when_idle(&mut s.client)?;
        s.server.reply(
            "POST /__host/uploads.example.test/upload",
            MockReply { body: br#"{"link":"https://cdn.example.test/r.png"}"#.to_vec(), ..MockReply::default() },
        );
        trigger_job(&mut s.client, "tasks.configure_upload", json!({ "imageDestination": "CustomImageUploader", "afterUpload": 8 }))?;
        trigger_job(
            &mut s.client,
            "capture.fullscreen",
            json!({ "settings": { "UseDefaultAfterCaptureJob": false, "AfterCaptureJob": "UploadImageToHost" } }),
        )?;
        wait_for(Duration::from_secs(20), "the upload", || {
            s.server.received().into_iter().find(|r| r.method == "POST")
        })?;
        when_idle(&mut s.client)?;
        // 1. Show the response of the first task
        trigger_job(&mut s.client, "tasks.show_response", json!({ "task": 1 }))?;
        // 2. The Response text section holds the host's body
        wait_for(Duration::from_secs(20), "the section tabs", || has_node(s, "response", "s-upl-response-nav-text").then_some(()))?;
        s.client.call("ui.clickId", json!({ "id": "s-upl-response-nav-text", "viewport": "response" }))?;
        let body = wait_for(Duration::from_secs(20), "the response text", || {
            let tree = s.client.inspect("response").ok()?;
            let node = tree["nodes"].as_array()?.iter().find(|n| n["id"].as_str() == Some("s-upl-response-text"))?.clone();
            node["value"].as_str().map(str::to_owned)
        })?;
        // The shared mock keeps its first reply, so only the host and the field are compared
        assert!(body.contains("\"link\":\"https://cdn.example.test/"), "response: {body}");
        Ok(())
    })
    .unwrap();
}

/// Whether the destination settings window has drawn a card of the page `page` (the window names its cards
/// `s-dest-card-<page>-...`; the navigation lists every page, so only a card tells which page the window shows).
fn shows_destination_page(s: &mut sx_e2e_client::session::Session, page: &str) -> bool {
    // A window that has not drawn has no tree
    let Ok(tree) = sx_e2e_client::destinations::tree(&mut s.client) else {
        // No tree, no card
        return false;
    };
    !sx_e2e_client::destinations::ids_with(&tree, &format!("s-dest-card-{page}-")).is_empty()
}

/// Covers: [F-UP-06][FS-08-06] R-18: an upload to a destination that is not set up fails with the destination's name and opens
/// the destination settings window on that page; a configured destination opens no window
#[test]
fn an_upload_to_a_destination_that_is_not_set_up_opens_its_settings_page() {
    // The app of its own: the window this case opens must not stay behind in the shared one
    let mut s = sx_e2e_client::session::Session::start(&options()).expect("the app starts");
    when_idle(&mut s.client).expect("the app is idle");
    let upload_flags = json!({ "settings": { "UseDefaultAfterCaptureJob": false,
        "AfterCaptureJob": "SaveImageToFile, UploadImageToHost" } });
    // 1. A configured destination (the custom host): the upload completes and no settings window opens
    s.server.reply(
        "POST /__host/uploads.example.test/upload",
        MockReply {
            body: br#"{"link":"https://cdn.example.test/ok.png"}"#.to_vec(),
            ..MockReply::default()
        },
    );
    trigger_job(
        &mut s.client,
        "tasks.configure_upload",
        json!({ "imageDestination": "CustomImageUploader" }),
    )
    .expect("configure the upload");
    trigger_job(&mut s.client, "capture.fullscreen", upload_flags.clone()).expect("capture");
    wait_for(Duration::from_secs(20), "the configured upload", || {
        sx_e2e_client::main_window::tasks_of(&mut s.client)
            .ok()?
            .iter()
            .find(|t| t["phase"] == "completed")
            .cloned()
    })
    .expect("the upload completes");
    assert!(
        !shows_destination_page(&mut s, "imgur"),
        "a configured upload opened the settings"
    );
    // 2. Imgur with a user account and no login is not set up: nothing is sent, the task fails
    sx_e2e_client::destinations::patch_uploaders(&mut s.client, &json!({ "ImgurAccountType": "User" }))
        .expect("the Imgur account type");
    // Only uploads are posts: background requests of the app are gets
    let posts = |s: &sx_e2e_client::session::Session| {
        s.server.received().iter().filter(|r| r.method == "POST").count()
    };
    let sent = posts(&s);
    trigger_job(
        &mut s.client,
        "tasks.configure_upload",
        json!({ "imageDestination": "Imgur" }),
    )
    .expect("configure the upload");
    trigger_job(&mut s.client, "capture.fullscreen", upload_flags).expect("capture");
    wait_for(Duration::from_secs(20), "the failed task", || {
        sx_e2e_client::main_window::tasks_of(&mut s.client)
            .ok()?
            .iter()
            .find(|t| t["phase"] == "failed")
            .cloned()
    })
    .expect("the upload fails");
    // 3. The destination settings window opens on the Imgur page
    wait_for(Duration::from_secs(20), "the Imgur settings page", || {
        shows_destination_page(&mut s, "imgur").then_some(())
    })
    .expect("the settings window opens on Imgur");
    // The failed upload sent nothing to any host
    assert_eq!(
        s.server.received().len(),
        sent,
        "the failed upload sent a request"
    );
}
