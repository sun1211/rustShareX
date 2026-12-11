//! The steps the upload entry suites share (`$TS` `upload-entries`, `upload-entry-windows` and `upload-after-flags`): the mock
//! host as the custom uploader of every data type (`support/pipeline.ts` `useMockUploader`), the uploads that reached it
//! (`uploadsOf`), text and files on the clipboard, a job that opens one of the upload windows (`jobDialog`) and the cleanup that
//! ends a window a failed case left open (`closePipelineWindows`).
//!
//! Original: none. Ported from: `$TS` `apps/desktop/e2e/support/pipeline.ts` and `support/harness.ts` (`triggerJobOnFile`,
//! `writeClipboardText`, `whenIdle`).

use crate::client::Client;
use crate::destinations::{node, patch_uploaders};
use crate::harness::{trigger_job, when_idle};
use crate::mock_http::{MockServer, Received};
use crate::pipeline::{close_pipeline_windows, dismiss_questions, wait_for_dialog};
use crate::service_hosts::{body_reply, set_application};
use crate::session::{FileSession, Session, SessionOptions, run_test};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// The options of an upload suite's app launch (`$TS` `useSession({ layout: "single" })`, with `mockProviders: true` for the suites
/// that script provider hosts): the one-display fake screen. `app` is the path of the built binary, which only the test crate
/// knows (`env!("CARGO_BIN_EXE_sharex-desktop")`).
pub fn options(app: &str, mock_providers: bool) -> Result<SessionOptions, String> {
    let layout = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/display-layouts/single")
        .canonicalize()
        .map_err(|e| format!("the one-display fixture folder: {e}"))?;
    Ok(SessionOptions {
        app: app.into(),
        env: vec![(
            "SHAREX_E2E_FAKE_CAPTURE".to_owned(),
            layout.to_string_lossy().into_owned(),
        )],
        mock_providers,
        ..SessionOptions::default()
    })
}

/// Runs one case on the file's app (launched with [`options`] on first use) and then ends what it left open (`$TS`
/// `afterEach(() => closePipelineWindows(app))`): a failed case can leave an upload window or a question, and the next case's
/// reset would wait for it. A body that panics (a failed assertion) is cleaned up too, then the panic goes on.
pub fn run_upload_case(
    slot: &'static FileSession,
    app: &str,
    mock_providers: bool,
    file: &str,
    case: &str,
    body: impl FnOnce(&mut Session) -> Result<(), String>,
) -> Result<(), String> {
    run_test(slot, &options(app, mock_providers)?, file, case, |s| {
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| body(s)));
        // Windows, questions and tasks the case left behind end here, whatever the case did
        close_upload_windows(&mut s.client);
        // A panic goes on to fail the test with its own message
        match outcome {
            Ok(result) => result,
            Err(panic) => std::panic::resume_unwind(panic),
        }
    })
}

/// Ends the upload windows, the questions and the tasks a case left open: an open clipboard, URL or text window is answered
/// with Cancel (the command refuses when none is open, which is the normal case), then the rest as the destination suites do.
pub fn close_upload_windows(client: &mut Client) {
    // Cancel of the open upload prompt; "no prompt is open" is not a failure
    let _ = trigger_job(client, "tasks.prompt_answer", json!({ "cancel": true }));
    dismiss_questions(client);
    let _ = close_pipeline_windows(client);
}

/// Makes the mock host the custom image, file and text uploader and the URL shortener, and the destination of every data type
/// (`$TS` `useMockUploader`): the host answers `{ "link": … }` on `/upload` and `{ "short": … }` on `/shorten`, uploader 0 takes
/// images, files and text, uploader 1 shortens URLs.
pub fn use_mock_uploader(client: &mut Client, server: &MockServer) -> Result<(), String> {
    let host = server.url();
    // 1. The URL templates of the uploaders read these two answers
    server.reply(
        "POST /upload",
        body_reply(&json!({ "link": format!("{host}/i/shot.png") }).to_string()),
    );
    server.reply(
        "POST /shorten",
        body_reply(&json!({ "short": format!("{host}/s/1") }).to_string()),
    );
    // 2. The uploaders document: uploader 0 for the three data types, uploader 1 shortens
    patch_uploaders(
        client,
        &json!({
            "CustomUploadersList": [
                {
                    "Version": "20.0.0", "Name": "Mock host", "DestinationType": "ImageUploader, FileUploader, TextUploader",
                    "RequestMethod": "POST", "RequestURL": format!("{host}/upload"), "Body": "MultipartFormData",
                    "FileFormName": "file", "URL": "{json:link}"
                },
                {
                    "Version": "20.0.0", "Name": "Mock shortener", "DestinationType": "URLShortener",
                    "RequestMethod": "POST", "RequestURL": format!("{host}/shorten"), "Body": "MultipartFormData",
                    "Arguments": { "url": "{input}" }, "URL": "{json:short}"
                }
            ],
            "CustomImageUploaderSelected": 0, "CustomFileUploaderSelected": 0, "CustomTextUploaderSelected": 0,
            "CustomURLShortenerSelected": 1
        }),
    )?;
    // 3. Every data type goes to the custom uploader
    set_application(
        client,
        &[
            (
                "DefaultTaskSettings.ImageDestination",
                json!("CustomImageUploader"),
            ),
            ("DefaultTaskSettings.FileDestination", json!("CustomFileUploader")),
            ("DefaultTaskSettings.TextDestination", json!("CustomTextUploader")),
            (
                "DefaultTaskSettings.URLShortenerDestination",
                json!("CustomURLShortener"),
            ),
        ],
    )
}

/// The multipart requests the mock host received on the upload route (`$TS` `uploadsOf`).
pub fn uploads_of(server: &MockServer) -> Vec<Received> {
    server
        .received()
        .into_iter()
        .filter(|r| r.method == "POST" && r.url == "/upload")
        .collect()
}

/// Puts text on the clipboard fake (`$TS` `writeClipboardText`).
pub fn write_clipboard_text(client: &mut Client, text: &str) -> Result<(), String> {
    client
        .call("platform.fake.clipboard.write", json!({ "text": text }))
        .map(|_| ())
}

/// Empties the clipboard fake (`$TS` `clipboard.clear()`).
pub fn clear_clipboard(client: &mut Client) -> Result<(), String> {
    client
        .call("platform.fake.clipboard.write", json!({}))
        .map(|_| ())
}

/// The text the clipboard fake holds, empty when it holds none (`$TS` `readClipboard().text`).
pub fn clipboard_text(client: &mut Client) -> Result<String, String> {
    Ok(crate::pipeline::read_clipboard(client)?.text.unwrap_or_default())
}

/// Runs the job `job` on `file` as the shell does when it hands a file over (`$TS` `triggerJobOnFile`), without waiting.
pub fn trigger_job_on_file(client: &mut Client, job: &str, file: &Path) -> Result<(), String> {
    trigger_job(
        client,
        "jobs.run",
        json!({ "job": job, "file": file.to_string_lossy() }),
    )
    .map(|_| ())
}

/// Runs the job `job` as a hotkey does, without a file (`$TS` `triggerJob`), without waiting.
pub fn trigger_hotkey_job(client: &mut Client, job: &str) -> Result<(), String> {
    trigger_job(client, "jobs.run", json!({ "job": job })).map(|_| ())
}

/// Uploads a file through the `FileUpload` job and waits for the queue (`$TS` `uploadFile`).
pub fn upload_file(client: &mut Client, path: &Path) -> Result<(), String> {
    trigger_job_on_file(client, "FileUpload", path)?;
    when_idle(client)
}

/// A file in the scratch input folder of the personal folder, written with `content` (`$TS` `inputFile`).
pub fn input_file(personal_folder: &Path, name: &str, content: &[u8]) -> Result<PathBuf, String> {
    // The folder is created on first use
    let folder = personal_folder.join("e2e-input");
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let path = folder.join(name);
    std::fs::write(&path, content).map_err(|e| e.to_string())?;
    Ok(path)
}

/// Runs the job `job` and waits until the window `viewport` draws its widget `id` (`$TS` `jobDialog`: the job, then the page of
/// the dialog); returns the window's tree.
pub fn job_dialog(client: &mut Client, job: &str, viewport: &str, id: &str) -> Result<Value, String> {
    trigger_hotkey_job(client, job)?;
    wait_for_dialog(client, viewport, id)
}

/// Whether the window `viewport` draws the widget `id` now.
pub fn has_node(client: &mut Client, viewport: &str, id: &str) -> bool {
    client
        .inspect(viewport)
        .ok()
        .is_some_and(|tree| node(&tree, id).is_some())
}

/// The text of the widget `id` of the window `viewport`: its value, else its label (`$TS` `inputValue` / `textContent`).
pub fn text_in(client: &mut Client, viewport: &str, id: &str) -> Result<String, String> {
    let tree = client.inspect(viewport)?;
    crate::destinations::text_of(&tree, id).ok_or_else(|| format!("no node `{id}` in `{viewport}`"))
}

/// Every text (labels and values) the window `viewport` shows now, one per line.
pub fn all_text(client: &mut Client, viewport: &str) -> Result<Vec<String>, String> {
    Ok(crate::screens::texts_in(&client.inspect(viewport)?))
}

/// The checks of one case that are read-only observations of a window (its text, its title, its widgets): each is evaluated and the
/// failures are reported together at the end, so one run names every difference of the window instead of the first one only
/// (`$TS` stops at the first failed `expect`, which hides the later ones).
#[derive(Default)]
pub struct Checks {
    failed: Vec<String>,
}

impl Checks {
    /// A check that `actual` is `expected`.
    pub fn eq<T: PartialEq + std::fmt::Debug>(&mut self, what: &str, actual: T, expected: T) {
        // A difference is kept with both values; an equal pair passes silently
        if actual != expected {
            self.failed
                .push(format!("{what}: expected {expected:?}, got {actual:?}"));
        }
    }

    /// A check that `ok` holds; `detail` says what was seen when it does not.
    pub fn is(&mut self, what: &str, ok: bool, detail: impl FnOnce() -> String) {
        // A failed condition is kept with what was seen
        if !ok {
            self.failed.push(format!("{what}: {}", detail()));
        }
    }

    /// Fails the case with every failed check, one per line.
    pub fn finish(self) {
        assert!(
            self.failed.is_empty(),
            "{} check(s) failed:\n{}",
            self.failed.len(),
            self.failed.join("\n")
        );
    }
}
