//! URL sharing destinations on the real app (flow 10, F-DST-007, 019, 051, 065, 066..078, 008, 020, 049 and F-UP-18) of `$TS`
//! `destination-sharing.test.ts`: after an upload the ShareURL step hands the uploaded link to the chosen sharing service. Most
//! services open a share page in the browser (the launcher fake's log), Pushbullet pushes the link, Email asks for the
//! recipient; the custom uploaders and the redirect destinations take each kind of data.
//!
//! The `$TS` file has eight `it` blocks, one of them over a table of ten services: each table row and each block is its own
//! test here (seventeen). The mock host is the custom uploader of every data type (`$TS` `useMockUploader`) and the settings
//! are in the spelling of the Rust documents (`UploadersConfig.json`, `ApplicationConfig.json`; every `$TS` key has its
//! counterpart; the name pattern `shot` and the UniqueName file-exist action are set on the live pipeline with
//! `tasks.configure_pipeline`, as the other destination suites do, and `nameFormatPatternActiveWindow` is not needed by a
//! full-screen capture). The jobs feature runs with the
//! schema's default task settings, not the document's, so the destinations and the after-upload tasks are also set on the
//! upload step (`tasks.configure_upload`), as the other destination suites do.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::client::Client;
use sx_e2e_client::destinations::{node, patch_uploaders};
use sx_e2e_client::harness::{trigger_job, wait_for, when_idle};
use sx_e2e_client::main_window::tasks_of;
use sx_e2e_client::mock_http::{MockServer, Received};
use sx_e2e_client::pipeline::{
    capture_with, configure_pipeline, read_clipboard, shell_log, start_capture, wait_for_dialog,
};
use sx_e2e_client::service_hosts::{
    body_reply, decode_uri_component, multipart_file_name, run_case, set_application, wait_for_link,
    wait_for_request, write_input_file,
};
use sx_e2e_client::session::{FileSession, Session};

static APP: FileSession = OnceLock::new();

/// `AfterUploadTasks::ShareURL`, the bit `tasks.configure_upload` takes (`$TS` `afterUploadJob: "ShareURL"`).
const SHARE_URL: u32 = 1 << 2;

/// `AfterUploadTasks::CopyURLToClipboard` (`$TS` `afterUploadJob: "CopyURLToClipboard"`).
const COPY_URL: u32 = 1 << 3;

/// The viewport of the shared question window (S-COM-02, S-DEST-03, ...).
const DIALOG: &str = "dialog";

/// The address of the uploaded picture the mock host answers with (`$TS` `uploaded()`).
fn uploaded(server: &MockServer) -> String {
    format!("{}/i/shot.png", server.url())
}

/// The multipart requests the mock host received on the upload route (`$TS` `uploadsOf`).
fn uploads_of(server: &MockServer) -> Vec<Received> {
    server
        .received()
        .into_iter()
        .filter(|r| r.method == "POST" && r.url == "/upload")
        .collect()
}

/// The file names of the uploads so far, in order.
fn upload_names(server: &MockServer) -> Vec<Option<String>> {
    uploads_of(server)
        .iter()
        .map(|r| multipart_file_name(&r.body))
        .collect()
}

/// How many toasts the app has shown since it started (the `$TS` `toastLog` length).
fn toasts_shown(client: &mut Client) -> Result<u64, String> {
    let state = client.call("state.inspect", json!({}))?;
    state["slices"]["sx_feature_notifications::state::NotificationsState"]["shown"]
        .as_u64()
        .ok_or_else(|| "no `shown` counter in the notifications state".to_owned())
}

/// What the launcher fake got and how the tasks ended, for the message of a share page that never opened.
fn share_evidence(client: &mut Client) -> String {
    let launched = shell_log(client);
    let tasks: Vec<String> = tasks_of(client)
        .unwrap_or_default()
        .iter()
        .map(|t| {
            format!(
                "{} phase={} errors={} status={}",
                t["name"], t["phase"], t["errorCount"], t["statusText"]
            )
        })
        .collect();
    format!("the launcher got {launched:?}; the tasks: {tasks:?}")
}

/// Closes the toast an earlier case left on screen (`notifications.close_active`) and waits until none is held or drawn: an
/// open toast keeps the app repainting, so the settle that starts the next case would time out for a reason of the case before.
fn close_toast(client: &mut Client) -> Result<(), String> {
    trigger_job(client, "notifications.close_active", json!({ "autoHide": true }))?;
    wait_for(Duration::from_secs(10), "the toast closed", || {
        let state = client.call("state.inspect", json!({})).ok()?;
        let held =
            state["slices"]["sx_feature_notifications::state::NotificationsState"]["currentId"].is_null();
        // The feature holds none and the toast window has no tree
        (held && client.inspect("toast").is_err()).then_some(())
    })
}

/// Makes the mock host the custom image, file and text uploader and the URL shortener, and the destination of every data
/// type; uploads are on and unasked, the capture is saved as `shot.png`, and the after-upload task is ShareURL (`$TS`
/// `beforeEach` with `useMockUploader`).
fn begin(s: &mut Session) -> Result<(), String> {
    close_toast(&mut s.client)?;
    when_idle(&mut s.client)?;
    let host = s.server.url();
    // 1. The host answers `{ "link": … }` on /upload and `{ "short": … }` on /shorten; the URL templates read them
    s.server.reply(
        "POST /upload",
        body_reply(&json!({ "link": uploaded(&s.server) }).to_string()),
    );
    s.server.reply(
        "POST /shorten",
        body_reply(&json!({ "short": format!("{host}/s/1") }).to_string()),
    );
    // 2. Uploader 0 takes images, files and text; uploader 1 shortens URLs
    patch_uploaders(
        &mut s.client,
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
    // 3. Every data type goes to the custom uploader, uploads are on and unasked, the link is shared afterwards
    set_application(
        &mut s.client,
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
            ("ShowLargeFileSizeWarning", json!(0)),
            ("ShowMultiUploadWarning", json!(false)),
            ("DisableUpload", json!(false)),
            ("ShowClipboardContentViewer", json!(false)),
            (
                "DefaultTaskSettings.AfterCaptureJob",
                json!("SaveImageToFile, UploadImageToHost"),
            ),
            ("DefaultTaskSettings.AfterUploadJob", json!("ShareURL")),
        ],
    )?;
    // The picture is saved as `shot.png` (the name pattern `shot`, a taken name gets a unique one)
    configure_pipeline(&mut s.client, &s.personal_folder, &json!({}))?;
    // 4. The upload step is what the jobs read: the destinations, and the link shared afterwards
    upload_step(
        &mut s.client,
        &json!({
            "imageDestination": "CustomImageUploader", "fileDestination": "CustomFileUploader",
            "textDestination": "CustomTextUploader", "shortenerDestination": "CustomURLShortener",
            "afterUpload": SHARE_URL
        }),
    )
}

/// Sets members of the upload step (`tasks.configure_upload`), after the documents' own edits were taken over.
fn upload_step(client: &mut Client, patch: &Value) -> Result<(), String> {
    // The document edits before it reach the step through a reaction; the step's own settings go last
    client.settle(Duration::from_secs(5))?;
    trigger_job(client, "tasks.configure_upload", patch.clone()).map(|_| ())
}

/// Runs one case after `begin`.
fn run(test: &str, body: impl FnOnce(&mut Session) -> Result<(), String>) {
    run_case(
        &APP,
        env!("CARGO_BIN_EXE_sharex-desktop"),
        "destination_sharing",
        test,
        |s: &mut Session| {
            begin(s)?;
            body(s)
        },
    )
    .unwrap();
}

/// Picks the sharing service in the document and on the upload step (`$TS` `urlSharingServiceDestination`).
fn pick_service(s: &mut Session, service: &str) -> Result<(), String> {
    set_application(
        &mut s.client,
        &[("DefaultTaskSettings.URLSharingServiceDestination", json!(service))],
    )?;
    upload_step(&mut s.client, &json!({ "sharingDestination": service }))
}

/// One row of the share-page table: the service picked, a capture uploaded, and the browser got the share page with the
/// picture's address percent-encoded in it.
fn share_page(test: &str, service: &str, page: &str) {
    run(test, |s| {
        // 1. Pick the service, capture and upload
        pick_service(s, service)?;
        capture_with(&mut s.client, "SaveImageToFile, UploadImageToHost")?;
        // 2. The browser got the share page with the picture's address (percent-encoded)
        let opened = wait_for(Duration::from_secs(15), &format!("{service} share page"), || {
            shell_log(&mut s.client)
                .ok()?
                .into_iter()
                .find(|e| e.kind == "url" && e.target.starts_with(page))
        })
        .map_err(|e| format!("{e}; {}", share_evidence(&mut s.client)))?;
        // The address is the first query member after the page prefix
        let tail = opened.target[page.len()..].split('&').next().unwrap_or_default();
        let address = decode_uri_component(tail);
        assert!(
            address.contains(&uploaded(&s.server)),
            "the share page {} does not hold {}",
            opened.target,
            uploaded(&s.server)
        );
        Ok(())
    });
}

/// Covers: [F-DST-067] Facebook: the share page opens with the uploaded link encoded in it
/// Ported: $TS destination-sharing.test.ts:33
#[test]
fn facebook_opens_the_share_page_with_the_uploaded_link_encoded_in_it() {
    share_page(
        "facebook",
        "Facebook",
        "https://www.facebook.com/sharer/sharer.php?u=",
    );
}

/// Covers: [F-DST-068] Reddit: the share page opens with the uploaded link encoded in it
/// Ported: $TS destination-sharing.test.ts:34
#[test]
fn reddit_opens_the_share_page_with_the_uploaded_link_encoded_in_it() {
    share_page("reddit", "Reddit", "https://www.reddit.com/submit?url=");
}

/// Covers: [F-DST-069] Pinterest: the share page opens with the uploaded link encoded in it
/// Ported: $TS destination-sharing.test.ts:35
#[test]
fn pinterest_opens_the_share_page_with_the_uploaded_link_encoded_in_it() {
    share_page(
        "pinterest",
        "Pinterest",
        "https://pinterest.com/pin/create/button/?url=",
    );
}

/// Covers: [F-DST-070] Tumblr: the share page opens with the uploaded link encoded in it
/// Ported: $TS destination-sharing.test.ts:36
#[test]
fn tumblr_opens_the_share_page_with_the_uploaded_link_encoded_in_it() {
    share_page("tumblr", "Tumblr", "https://www.tumblr.com/share?v=3&u=");
}

/// Covers: [F-DST-071] LinkedIn: the share page opens with the uploaded link encoded in it
/// Ported: $TS destination-sharing.test.ts:37
#[test]
fn linkedin_opens_the_share_page_with_the_uploaded_link_encoded_in_it() {
    share_page(
        "linkedin",
        "LinkedIn",
        "https://www.linkedin.com/shareArticle?url=",
    );
}

/// Covers: [F-DST-072] StumbleUpon: the share page opens with the uploaded link encoded in it
/// Ported: $TS destination-sharing.test.ts:38
#[test]
fn stumbleupon_opens_the_share_page_with_the_uploaded_link_encoded_in_it() {
    share_page(
        "stumbleupon",
        "StumbleUpon",
        "http://www.stumbleupon.com/submit?url=",
    );
}

/// Covers: [F-DST-073] Delicious: the share page opens with the uploaded link encoded in it
/// Ported: $TS destination-sharing.test.ts:39
#[test]
fn delicious_opens_the_share_page_with_the_uploaded_link_encoded_in_it() {
    share_page("delicious", "Delicious", "https://delicious.com/save?v=5&url=");
}

/// Covers: [F-DST-074] VK: the share page opens with the uploaded link encoded in it
/// Ported: $TS destination-sharing.test.ts:40
#[test]
fn vk_opens_the_share_page_with_the_uploaded_link_encoded_in_it() {
    share_page("vk", "VK", "https://vk.com/share.php?url=");
}

/// Covers: [F-DST-076] Google Image Search: the share page opens with the uploaded link encoded in it
/// Ported: $TS destination-sharing.test.ts:41
#[test]
fn google_image_search_opens_the_share_page_with_the_uploaded_link_encoded_in_it() {
    share_page(
        "google_image_search",
        "GoogleImageSearch",
        "https://lens.google.com/uploadbyurl?url=",
    );
}

/// Covers: [F-DST-077] Bing Visual Search: the share page opens with the uploaded link encoded in it
/// Ported: $TS destination-sharing.test.ts:42
#[test]
fn bing_visual_search_opens_the_share_page_with_the_uploaded_link_encoded_in_it() {
    share_page(
        "bing_visual_search",
        "BingVisualSearch",
        "https://www.bing.com/images/search?view=detailv2&iss=sbi&q=imgurl:",
    );
}

/// Covers: [F-DST-075] Pushbullet: the push carries the selected device, the link type and the uploaded address
/// Ported: $TS destination-sharing.test.ts:58
#[test]
fn pushbullet_pushes_the_uploaded_link_to_the_selected_device() {
    run("pushbullet", |s| {
        s.server.reply(
            "POST /__host/api.pushbullet.com/v2/pushes",
            body_reply(&json!({ "iden": "p1" }).to_string()),
        );
        patch_uploaders(
            &mut s.client,
            &json!({
                "PushbulletSettings": {
                    "UserAPIKey": "pbk", "DeviceList": [{ "Key": "dev1", "Name": "Phone" }], "SelectedDevice": 0
                }
            }),
        )?;
        pick_service(s, "Pushbullet")?;
        capture_with(&mut s.client, "SaveImageToFile, UploadImageToHost")?;
        // The push carries the device, the link type and the uploaded address
        let push = wait_for_request(&s.server, "/__host/api.pushbullet.com/v2/pushes")?;
        let body = String::from_utf8_lossy(&push.body).into_owned();
        assert!(body.contains("dev1"), "no device in the push: {body}");
        assert!(body.contains("link"), "no link type in the push: {body}");
        assert!(
            body.contains(&uploaded(&s.server)),
            "no uploaded address in the push: {body}"
        );
        Ok(())
    });
}

/// Covers: [F-DST-066] Email: the send-email window opens for the link and asks for the recipient; Cancel sends nothing and the task ends
/// Ported: $TS destination-sharing.test.ts:73
/// NOT VERIFIED: the placeholder `name@example.com` of the address field (the tree does not publish placeholders)
#[test]
fn email_asks_for_the_recipient_before_anything_is_sent() {
    run("email", |s| {
        patch_uploaders(
            &mut s.client,
            &json!({
                "EmailSmtpServer": "127.0.0.1", "EmailSmtpPort": 1, "EmailFrom": "me@example.com", "EmailPassword": "pw"
            }),
        )?;
        pick_service(s, "Email")?;
        start_capture(&mut s.client, "SaveImageToFile, UploadImageToHost")?;
        // 1. The send-email window opens for the link, with its address field
        let window = wait_for_dialog(&mut s.client, DIALOG, "s-dest-03")?;
        // The window stays open on a failed check, so the failure is returned and the case cleanup answers it
        if node(&window, "s-dest-03-to").is_none() {
            return Err(format!("the send-email window has no address field: {window}"));
        }
        // 2. Cancel: nothing is sent and the task ends
        s.client.call(
            "ui.clickId",
            json!({ "id": "s-dest-03-cancel", "viewport": DIALOG }),
        )?;
        when_idle(&mut s.client)
    });
}

/// Covers: [F-UP-18] share URL task: a URL on the clipboard is shared without uploading anything and without a completion toast
/// Ported: $TS destination-sharing.test.ts:89
#[test]
fn a_clipboard_url_is_shared_without_uploading_anything_and_without_a_completion_toast() {
    run("share_url_task", |s| {
        // 1. ClipboardUploadShareURL turns a clipboard URL into a share task
        set_application(
            &mut s.client,
            &[
                (
                    "DefaultTaskSettings.UploadSettings.ClipboardUploadShareURL",
                    json!(true),
                ),
                (
                    "DefaultTaskSettings.UploadSettings.ClipboardUploadURLContents",
                    json!(false),
                ),
                (
                    "DefaultTaskSettings.UploadSettings.ClipboardUploadShortenURL",
                    json!(false),
                ),
            ],
        )?;
        pick_service(s, "Reddit")?;
        let toasts_before = toasts_shown(&mut s.client)?;
        let uploads_before = uploads_of(&s.server).len();
        s.client.call(
            "platform.fake.clipboard.write",
            json!({ "text": "https://example.com/shared-page" }),
        )?;
        trigger_job(&mut s.client, "jobs.run", json!({ "job": "ClipboardUpload" }))?;
        when_idle(&mut s.client)?;
        // 2. The share page of the service opens with the clipboard URL
        let opened = wait_for(Duration::from_secs(15), "share page", || {
            shell_log(&mut s.client)
                .ok()?
                .into_iter()
                .find(|e| e.kind == "url" && e.target.starts_with("https://www.reddit.com/submit?url="))
        })
        .map_err(|e| format!("{e}; {}", share_evidence(&mut s.client)))?;
        assert!(
            decode_uri_component(&opened.target).contains("https://example.com/shared-page"),
            "the share page {} does not hold the clipboard URL",
            opened.target
        );
        // 3. Nothing was uploaded and a share job is silent: no completion toast
        assert_eq!(
            uploads_of(&s.server).len(),
            uploads_before,
            "something was uploaded"
        );
        assert_eq!(
            toasts_shown(&mut s.client)?,
            toasts_before,
            "a completion toast was shown"
        );
        Ok(())
    });
}

/// Covers: [F-DST-078] custom URL sharing service: the sharer sends its request to the user's URL with the uploaded link as the input
/// Ported: $TS destination-sharing.test.ts:109
#[test]
fn a_custom_sharing_service_sends_the_uploaded_link_to_the_users_sharing_url() {
    run("custom_sharing", |s| {
        let host = s.server.url();
        // 1. A custom sharing service: the link goes into the request URL
        patch_uploaders(
            &mut s.client,
            &json!({
                "CustomUploadersList": [
                    {
                        "Version": "20.0.0", "Name": "Mock host", "DestinationType": "ImageUploader, FileUploader, TextUploader",
                        "RequestMethod": "POST", "RequestURL": format!("{host}/upload"), "Body": "MultipartFormData",
                        "FileFormName": "file", "URL": "{json:link}"
                    },
                    {
                        "Version": "20.0.0", "Name": "Mock sharer", "DestinationType": "URLSharingService",
                        "RequestMethod": "GET", "Body": "None", "RequestURL": "https://share.example.org/go",
                        "Parameters": { "u": "{input}" }
                    }
                ],
                "CustomImageUploaderSelected": 0, "CustomURLSharingServiceSelected": 1
            }),
        )?;
        pick_service(s, "CustomURLSharingService")?;
        capture_with(&mut s.client, "SaveImageToFile, UploadImageToHost")?;
        // 2. The sharer sent its request to the user's URL with the uploaded address as the input
        let sent = wait_for_request(&s.server, "/__host/share.example.org/go")?;
        assert!(
            decode_uri_component(&sent.url).contains(&uploaded(&s.server)),
            "the sharer's request {} does not hold the uploaded address",
            sent.url
        );
        Ok(())
    });
}

/// Covers: [F-DST-007][F-DST-019][F-DST-051][F-DST-065] custom uploaders: the image, the text, the file and the URL to shorten each go to the custom uploader of their kind as their own request
/// Ported: $TS destination-sharing.test.ts:128
#[test]
fn the_custom_uploader_takes_an_image_a_text_a_file_and_a_url_to_shorten_each_as_its_own_request() {
    run("custom_uploaders", |s| {
        upload_step(&mut s.client, &json!({ "afterUpload": COPY_URL }))?;
        set_application(
            &mut s.client,
            &[("DefaultTaskSettings.AfterUploadJob", json!("CopyURLToClipboard"))],
        )?;
        let bin = write_input_file(&s.personal_folder)?;
        // 1. Image: the capture goes to the custom image uploader as the form's file field
        capture_with(&mut s.client, "SaveImageToFile, UploadImageToHost")?;
        assert_eq!(upload_names(&s.server), [Some("shot.png".to_owned())]);
        // 2. Text: the clipboard text goes to the custom text uploader
        s.client
            .call("platform.fake.clipboard.write", json!({ "text": "some text" }))?;
        trigger_job(&mut s.client, "jobs.run", json!({ "job": "ClipboardUpload" }))?;
        when_idle(&mut s.client)?;
        // 3. File: the file goes to the custom file uploader under its own name
        trigger_job(
            &mut s.client,
            "jobs.run",
            json!({ "job": "FileUpload", "file": bin.to_string_lossy() }),
        )?;
        when_idle(&mut s.client)?;
        let names = upload_names(&s.server);
        assert_eq!(names.len(), 3, "the uploads so far: {names:?}");
        assert_eq!(
            names.first(),
            Some(&Some("shot.png".to_owned())),
            "the image's name"
        );
        assert!(
            names
                .get(1)
                .and_then(Option::as_deref)
                .is_some_and(|n| n.ends_with(".txt")),
            "the text's name is {:?}, expected one ending in .txt",
            names.get(1)
        );
        assert_eq!(
            names.get(2),
            Some(&Some("report.bin".to_owned())),
            "the file's name"
        );
        // 4. URL: the custom shortener gets the address and its answer is the short link
        s.client.call(
            "platform.fake.clipboard.write",
            json!({ "text": "https://example.com/long" }),
        )?;
        trigger_job(&mut s.client, "jobs.run", json!({ "job": "ShortenURL" }))?;
        wait_for_dialog(&mut s.client, "url-upload", "s-upl-url-input")?;
        s.client.call(
            "ui.clickId",
            json!({ "id": "s-upl-url-input", "viewport": "url-upload" }),
        )?;
        s.client
            .call("ui.key", json!({ "key": "Enter", "viewport": "url-upload" }))?;
        when_idle(&mut s.client)?;
        let short = format!("{}/s/1", s.server.url());
        wait_for_link(&mut s.client, &s.server, &short, 5)?;
        // Every task of the run ended well
        let phases: Vec<Value> = tasks_of(&mut s.client)?
            .iter()
            .map(|t| t["phase"].clone())
            .collect();
        assert!(
            phases.iter().all(|p| p == "completed"),
            "the tasks' phases are {phases:?}"
        );
        Ok(())
    });
}

/// Covers: [F-DST-008][F-DST-020] FileUploader redirect: an image or a text sent to the FileUploader destination goes to the file destination
/// Ported: $TS destination-sharing.test.ts:158
#[test]
fn an_image_or_text_sent_to_the_file_uploader_destination_goes_to_the_file_destination() {
    run("file_uploader_redirect", |s| {
        // 1. Image and text both point at the FileUploader entry; the file destination is the mock host
        set_application(
            &mut s.client,
            &[
                ("DefaultTaskSettings.ImageDestination", json!("FileUploader")),
                ("DefaultTaskSettings.TextDestination", json!("FileUploader")),
                (
                    "DefaultTaskSettings.ImageFileDestination",
                    json!("CustomFileUploader"),
                ),
                (
                    "DefaultTaskSettings.TextFileDestination",
                    json!("CustomFileUploader"),
                ),
                ("DefaultTaskSettings.AfterUploadJob", json!("CopyURLToClipboard")),
            ],
        )?;
        upload_step(
            &mut s.client,
            &json!({
                "imageDestination": "FileUploader", "textDestination": "FileUploader",
                "imageFileDestination": "CustomFileUploader", "textFileDestination": "CustomFileUploader",
                "afterUpload": COPY_URL
            }),
        )?;
        capture_with(&mut s.client, "SaveImageToFile, UploadImageToHost")?;
        s.client
            .call("platform.fake.clipboard.write", json!({ "text": "some text" }))?;
        trigger_job(&mut s.client, "jobs.run", json!({ "job": "ClipboardUpload" }))?;
        when_idle(&mut s.client)?;
        // 2. Both reached the file destination's host
        assert_eq!(
            uploads_of(&s.server).len(),
            2,
            "the uploads that reached the host"
        );
        Ok(())
    });
}

/// Covers: [F-DST-049] SharedFolder: the file is copied into the account's folder and the copied address is the web home plus its name
/// Ported: $TS destination-sharing.test.ts:172
#[test]
fn a_shared_folder_copies_the_file_into_the_folder_and_copies_the_address_built_from_its_web_home() {
    run("shared_folder", |s| {
        let root = s.personal_folder.join("shared-root");
        std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
        // The file's name is what the folder receives and the address ends with (`folder.bin`)
        let input = s.personal_folder.join("e2e-input");
        std::fs::create_dir_all(&input).map_err(|e| e.to_string())?;
        let bin = input.join("folder.bin");
        std::fs::write(&bin, "shared body").map_err(|e| e.to_string())?;
        // 1. An account whose web home maps the folder to a site
        patch_uploaders(
            &mut s.client,
            &json!({
                "LocalhostAccountList": [{
                    "Name": "Share", "LocalhostRoot": root.to_string_lossy(), "Port": 80, "SubFolderPath": "",
                    "HttpHomePath": "https://files.example.org/pub", "HttpHomePathAutoAddSubFolderPath": true,
                    "HttpHomePathNoExtension": false, "RemoteProtocol": "https"
                }],
                "LocalhostSelectedFiles": 0
            }),
        )?;
        set_application(
            &mut s.client,
            &[
                ("DefaultTaskSettings.FileDestination", json!("SharedFolder")),
                ("DefaultTaskSettings.AfterUploadJob", json!("CopyURLToClipboard")),
            ],
        )?;
        upload_step(
            &mut s.client,
            &json!({ "fileDestination": "SharedFolder", "afterUpload": COPY_URL }),
        )?;
        // 2. Upload the file
        trigger_job(
            &mut s.client,
            "jobs.run",
            json!({ "job": "FileUpload", "file": bin.to_string_lossy() }),
        )?;
        when_idle(&mut s.client)?;
        // 3. The file is in the folder and the copied address is the web home plus the name
        let copied = std::fs::read_to_string(root.join("folder.bin")).map_err(|e| {
            format!(
                "folder.bin is not in the shared folder: {e}; the tasks: {:?}",
                tasks_of(&mut s.client).unwrap_or_default()
            )
        })?;
        assert_eq!(copied, "shared body");
        assert_eq!(
            read_clipboard(&mut s.client)?.text.as_deref(),
            Some("https://files.example.org/pub/folder.bin")
        );
        Ok(())
    });
}
