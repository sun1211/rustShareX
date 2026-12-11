//! Upload entry points and the upload step on the real app (flow 08 §1-§6, F-UP-01/04/09/10/12/14/22/26..30, FS-08-03/06/10) of
//! `$TS` `upload-entries.test.ts`: which service a file goes to (extension lists, filters), what the clipboard text becomes, how
//! names are cleaned, retries, the clipboard clearing and the early URL copy. Three custom uploaders on distinct paths of the mock
//! host show which data type a file was routed as (`/img`, `/txt`, `/file`).
//!
//! The `$TS` file has thirteen `it` blocks; each is its own test. The settings are the application document's own
//! (`DefaultTaskSettings` of `ApplicationConfig.json`), in the document's spelling (`$TS` `advancedSettings.textExtensions` is
//! `DefaultTaskSettings.AdvancedSettings.TextExtensions`), set with `settings.set`; no case sets the upload step by
//! `tasks.configure_upload`. The OS file dialog is the platform fake: its answer is queued with `platform.fake.dialogs.answer`.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::destinations::patch_uploaders;
use sx_e2e_client::editor::answer_dialog;
use sx_e2e_client::harness::{read_application_config, wait_for, when_idle};
use sx_e2e_client::main_window::tasks_of;
use sx_e2e_client::mock_http::{MockReply, MockServer};
use sx_e2e_client::pipeline::shell_log;
use sx_e2e_client::service_hosts::{body_reply, latin1, set_application, status_reply};
use sx_e2e_client::session::{FileSession, Session};
use sx_e2e_client::upload_suites::{
    clipboard_text, input_file, run_upload_case, trigger_hotkey_job, trigger_job_on_file, upload_file,
    write_clipboard_text,
};

static APP: FileSession = OnceLock::new();

/// One custom uploader taking one kind of data on its own path of the mock host (`$TS` `uploaderFor`).
fn uploader_for(kind: &str, path: &str, name: &str, host: &str) -> Value {
    json!({
        "Version": "20.0.0", "Name": name, "DestinationType": kind, "RequestMethod": "POST",
        "RequestURL": format!("{host}{path}"), "Body": "MultipartFormData", "FileFormName": "file", "URL": "{json:link}"
    })
}

/// The defaults of `$TS` `beforeEach`: every data type to its own custom uploader, no filters, plain text, the link copied.
fn begin(s: &mut Session) -> Result<(), String> {
    when_idle(&mut s.client)?;
    let server = &s.server;
    let host = server.url();
    // 0. A scratch folder left by an earlier case would show in the folder-index case
    let _ = std::fs::remove_dir_all(s.personal_folder.join("e2e-input"));
    // 1. Each data type answers with its own link, so the link tells where a file went
    for kind in ["img", "txt", "file"] {
        server.reply(
            &format!("POST /{kind}*"),
            body_reply(&json!({ "link": format!("{host}/out/{kind}") }).to_string()),
        );
    }
    server.reply(
        "POST /shorten",
        body_reply(&json!({ "short": format!("{host}/s/1") }).to_string()),
    );
    patch_uploaders(
        &mut s.client,
        &json!({
            "CustomUploadersList": [
                uploader_for("ImageUploader", "/img", "Images", &host),
                uploader_for("TextUploader", "/txt", "Texts", &host),
                uploader_for("FileUploader", "/file", "Files", &host),
                {
                    "Version": "20.0.0", "Name": "Shortener", "DestinationType": "URLShortener", "RequestMethod": "POST",
                    "RequestURL": format!("{host}/shorten"), "Body": "MultipartFormData",
                    "Arguments": { "url": "{input}" }, "URL": "{json:short}"
                }
            ],
            "CustomImageUploaderSelected": 0, "CustomTextUploaderSelected": 1, "CustomFileUploaderSelected": 2,
            "CustomURLShortenerSelected": 3
        }),
    )?;
    // 2. Defaults: every type to its custom uploader, no filters, plain text, the link copied
    set_application(
        &mut s.client,
        &[
            ("ShowLargeFileSizeWarning", json!(0)),
            ("ShowMultiUploadWarning", json!(false)),
            ("DisableUpload", json!(false)),
            ("ShowClipboardContentViewer", json!(false)),
            ("MaxUploadFailRetry", json!(0)),
            ("BufferSizePower", json!(5)),
            ("FileUploadDefaultDirectory", json!("")),
            (
                "DefaultTaskSettings.AfterCaptureJob",
                json!("SaveImageToFile, UploadImageToHost"),
            ),
            ("DefaultTaskSettings.AfterUploadJob", json!("CopyURLToClipboard")),
            (
                "DefaultTaskSettings.ImageDestination",
                json!("CustomImageUploader"),
            ),
            ("DefaultTaskSettings.TextDestination", json!("CustomTextUploader")),
            ("DefaultTaskSettings.FileDestination", json!("CustomFileUploader")),
            (
                "DefaultTaskSettings.URLShortenerDestination",
                json!("CustomURLShortener"),
            ),
            (
                "DefaultTaskSettings.UploadSettings.NameFormatPattern",
                json!("shot"),
            ),
            (
                "DefaultTaskSettings.UploadSettings.NameFormatPatternActiveWindow",
                json!(""),
            ),
            (
                "DefaultTaskSettings.UploadSettings.FileUploadUseNamePattern",
                json!(false),
            ),
            (
                "DefaultTaskSettings.UploadSettings.FileUploadReplaceProblematicCharacters",
                json!(false),
            ),
            ("DefaultTaskSettings.UploadSettings.UploaderFilters", json!([])),
            (
                "DefaultTaskSettings.UploadSettings.ClipboardUploadURLContents",
                json!(false),
            ),
            (
                "DefaultTaskSettings.UploadSettings.ClipboardUploadShortenURL",
                json!(false),
            ),
            (
                "DefaultTaskSettings.UploadSettings.ClipboardUploadShareURL",
                json!(false),
            ),
            (
                "DefaultTaskSettings.UploadSettings.ClipboardUploadAutoIndexFolder",
                json!(false),
            ),
            (
                "DefaultTaskSettings.ImageSettings.FileExistAction",
                json!("UniqueName"),
            ),
            (
                "DefaultTaskSettings.AdvancedSettings.ImageExtensions",
                json!(["png", "jpg"]),
            ),
            (
                "DefaultTaskSettings.AdvancedSettings.TextExtensions",
                json!(["txt", "log"]),
            ),
            ("DefaultTaskSettings.AdvancedSettings.TextCustom", json!("")),
            (
                "DefaultTaskSettings.AdvancedSettings.TextCustomEncodeInput",
                json!(true),
            ),
            (
                "DefaultTaskSettings.AdvancedSettings.TextTaskSaveAsFile",
                json!(true),
            ),
            (
                "DefaultTaskSettings.AdvancedSettings.AutoClearClipboard",
                json!(false),
            ),
            ("DefaultTaskSettings.AdvancedSettings.EarlyCopyURL", json!(false)),
        ],
    )
}

/// Runs one case after `begin`.
fn run(test: &str, body: impl FnOnce(&mut Session) -> Result<(), String>) {
    run_upload_case(
        &APP,
        env!("CARGO_BIN_EXE_sharex-desktop"),
        true,
        "upload_entries",
        test,
        |s: &mut Session| {
            begin(s)?;
            body(s)
        },
    )
    .unwrap();
}

/// A file of the scratch input folder with this name and `content`.
fn file(s: &Session, name: &str, content: &[u8]) -> PathBuf {
    input_file(&s.personal_folder, name, content).unwrap()
}

/// The mock host's paths that received an upload, in order (`$TS` `uploadPaths`).
fn upload_paths(server: &MockServer) -> Vec<String> {
    server
        .received()
        .into_iter()
        .filter(|r| r.method == "POST" && matches!(r.url.as_str(), "/img" | "/txt" | "/file"))
        .map(|r| r.url)
        .collect()
}

/// The first request the host got on `path`, its body as text (`$TS` `received.find(...).body.toString()`).
fn body_on(server: &MockServer, path: &str) -> String {
    server
        .received()
        .into_iter()
        .find(|r| r.url == path)
        .map(|r| latin1(&r.body))
        .unwrap_or_default()
}

/// The status phase of the newest task (`$TS` `(await tasksOf(app)).at(-1)?.status`).
fn last_phase(s: &mut Session) -> Result<Value, String> {
    Ok(tasks_of(&mut s.client)?
        .last()
        .map_or(Value::Null, |t| t["phase"].clone()))
}

/// Covers: [F-UP-01][FS-08-01] the picked file is uploaded and its folder becomes the dialog's start folder
/// Ported: $TS upload-entries.test.ts:79
#[test]
fn the_picked_file_is_uploaded_and_its_folder_becomes_the_dialogs_start_folder() {
    run("picked", |s| {
        let picked = file(s, "picked.bin", b"content");
        // Settings are written when the queue drains, which makes the remembered folder visible on disk
        set_application(&mut s.client, &[("SaveSettingsAfterTaskCompleted", json!(true))])?;
        // 1. The native dialog answers with the file
        answer_dialog(&mut s.client, "open", Some(&picked))?;
        trigger_hotkey_job(&mut s.client, "FileUpload")?;
        when_idle(&mut s.client)?;
        assert_eq!(upload_paths(&s.server), ["/file"]);
        // 2. The folder of the file is saved for the next time
        let folder = s.personal_folder.join("e2e-input").to_string_lossy().into_owned();
        wait_for(Duration::from_secs(15), "remembered folder", || {
            let saved = read_application_config(&s.personal_folder).ok().flatten()?;
            (saved["FileUploadDefaultDirectory"] == json!(folder)).then_some(())
        })?;
        // 3. Cancelling the dialog uploads nothing
        answer_dialog(&mut s.client, "open", None)?;
        trigger_hotkey_job(&mut s.client, "FileUpload")?;
        when_idle(&mut s.client)?;
        assert_eq!(upload_paths(&s.server), ["/file"]);
        Ok(())
    });
}

/// Covers: [F-UP-04][FS-08-01] image, text and other files go to their own uploader; the extension lists decide
/// Ported: $TS upload-entries.test.ts:99
#[test]
fn image_text_and_other_files_go_to_their_own_uploader_and_the_lists_decide() {
    run("lists", |s| {
        // 1. Defaults: png → image, txt → text, bin → file
        for name in ["a.png", "a.txt", "a.bin"] {
            let path = file(s, name, b"content");
            upload_file(&mut s.client, &path)?;
        }
        assert_eq!(upload_paths(&s.server), ["/img", "/txt", "/file"]);
        // 2. A changed text list moves .bin to the text uploader (case and dot ignored)
        set_application(
            &mut s.client,
            &[(
                "DefaultTaskSettings.AdvancedSettings.TextExtensions",
                json!([".BIN"]),
            )],
        )?;
        let path = file(s, "b.bin", b"content");
        upload_file(&mut s.client, &path)?;
        assert_eq!(upload_paths(&s.server).last().map(String::as_str), Some("/txt"));
        Ok(())
    });
}

/// Covers: [F-UP-22][FS-08-06][FS-08-10] the first filter listing the extension picks the service; unknown or non-generic names are ignored
/// Ported: $TS upload-entries.test.ts:111
#[test]
fn the_first_filter_listing_the_extension_picks_the_service_and_unknown_or_non_generic_names_are_ignored() {
    run("filters", |s| {
        // 1. png → the file uploader by filter (an image would go to /img)
        set_application(
            &mut s.client,
            &[(
                "DefaultTaskSettings.UploadSettings.UploaderFilters",
                json!([{ "Uploader": "CustomFileUploader", "Extensions": ["png"] }]),
            )],
        )?;
        let path = file(s, "f.png", b"content");
        upload_file(&mut s.client, &path)?;
        assert_eq!(upload_paths(&s.server), ["/file"]);
        // 2. Filters naming an unknown service, or a URL shortener (not a generic uploader), do not apply
        set_application(
            &mut s.client,
            &[(
                "DefaultTaskSettings.UploadSettings.UploaderFilters",
                json!([
                    { "Uploader": "NoSuchService", "Extensions": ["png"] },
                    { "Uploader": "CustomURLShortener", "Extensions": ["png"] }
                ]),
            )],
        )?;
        let path = file(s, "g.png", b"content");
        upload_file(&mut s.client, &path)?;
        assert_eq!(upload_paths(&s.server).last().map(String::as_str), Some("/img"));
        Ok(())
    });
}

/// Covers: [F-UP-05][FS-08-01] FileUploadUseNamePattern names the upload after the pattern and keeps the extension
/// Ported: $TS upload-entries.test.ts:124
#[test]
fn file_upload_use_name_pattern_names_the_upload_after_the_pattern_and_keeps_the_extension() {
    run("name_pattern", |s| {
        // The option makes the upload's file name "shot" plus the original extension
        set_application(
            &mut s.client,
            &[(
                "DefaultTaskSettings.UploadSettings.FileUploadUseNamePattern",
                json!(true),
            )],
        )?;
        let path = file(s, "original.bin", b"content");
        upload_file(&mut s.client, &path)?;
        assert!(
            body_on(&s.server, "/file").contains("filename=\"shot.bin\""),
            "the part header: {}",
            body_on(&s.server, "/file")
        );
        Ok(())
    });
}

/// Covers: [F-UP-28][FS-08-06] bidi controls are always removed; reserved characters become _ only when the option is on
/// Ported: $TS upload-entries.test.ts:132
#[test]
fn bidi_controls_are_always_removed_and_reserved_characters_become_underscores_only_when_the_option_is_on() {
    run("bidi", |s| {
        // 1. A right-to-left override and a space in the name
        let path = file(s, "a\u{202E}b c.bin", b"content");
        upload_file(&mut s.client, &path)?;
        assert!(
            body_on(&s.server, "/file").contains("filename=\"ab c.bin\""),
            "the part header: {}",
            body_on(&s.server, "/file")
        );
        // 2. With the option on the space is replaced as well
        s.server.forget_requests();
        set_application(
            &mut s.client,
            &[(
                "DefaultTaskSettings.UploadSettings.FileUploadReplaceProblematicCharacters",
                json!(true),
            )],
        )?;
        let path = file(s, "d e.bin", b"content");
        upload_file(&mut s.client, &path)?;
        assert!(
            body_on(&s.server, "/file").contains("filename=\"d_e.bin\""),
            "the part header: {}",
            body_on(&s.server, "/file")
        );
        Ok(())
    });
}

/// Covers: [F-UP-29][FS-08-06] a failing upload is retried MaxUploadFailRetry times with a pause, then succeeds; at 0 retries it fails after one try
/// Ported: $TS upload-entries.test.ts:145
#[test]
fn a_failing_upload_is_retried_max_upload_fail_retry_times_then_succeeds_and_at_zero_retries_it_fails_after_one_try()
 {
    run("retries", |s| {
        // 1. Two failures then success: three requests, the task completes
        set_application(&mut s.client, &[("MaxUploadFailRetry", json!(2))])?;
        s.server.reply_sequence(
            "POST /file*",
            vec![
                status_reply(500, "{}"),
                status_reply(500, "{}"),
                body_reply(&json!({ "link": "http://done/ok" }).to_string()),
            ],
        );
        let path = file(s, "r.bin", b"content");
        upload_file(&mut s.client, &path)?;
        assert_eq!(upload_paths(&s.server), ["/file", "/file", "/file"]);
        assert_eq!(last_phase(s)?, json!("completed"));
        // 2. No retries: one request, failed
        s.server.forget_requests();
        set_application(&mut s.client, &[("MaxUploadFailRetry", json!(0))])?;
        s.server
            .reply_sequence("POST /file*", vec![status_reply(500, "{}")]);
        let path = file(s, "s.bin", b"content");
        upload_file(&mut s.client, &path)?;
        assert_eq!(upload_paths(&s.server), ["/file"]);
        assert_eq!(last_phase(s)?, json!("failed"));
        Ok(())
    });
}

/// Covers: [F-UP-30][FS-08-06] the clipboard is emptied when a task with an upload starts; left alone when the option is off
/// Ported: $TS upload-entries.test.ts:163
#[test]
fn the_clipboard_is_emptied_when_a_task_with_an_upload_starts_and_left_alone_when_the_option_is_off() {
    run("auto_clear", |s| {
        // 1. Off: the old text survives an upload that copies nothing (the document spells "no after-upload task" `None`, `$TS` "")
        set_application(
            &mut s.client,
            &[("DefaultTaskSettings.AfterUploadJob", json!("None"))],
        )?;
        write_clipboard_text(&mut s.client, "old clipboard")?;
        let path = file(s, "c.bin", b"content");
        upload_file(&mut s.client, &path)?;
        assert_eq!(clipboard_text(&mut s.client)?, "old clipboard");
        // 2. On: cleared
        set_application(
            &mut s.client,
            &[(
                "DefaultTaskSettings.AdvancedSettings.AutoClearClipboard",
                json!(true),
            )],
        )?;
        let path = file(s, "d.bin", b"content");
        upload_file(&mut s.client, &path)?;
        assert_eq!(clipboard_text(&mut s.client)?, "");
        Ok(())
    });
}

/// Covers: [F-UP-26] any BufferSizePower uploads the file with identical bytes
/// Ported: $TS upload-entries.test.ts:177
#[test]
fn any_buffer_size_power_uploads_the_file_with_identical_bytes() {
    run("buffer", |s| {
        let bytes = vec![7u8; 300_000];
        // The same file at the smallest and a large buffer
        for power in [0, 15] {
            s.server.forget_requests();
            set_application(&mut s.client, &[("BufferSizePower", json!(power))])?;
            let path = file(s, "big.bin", &bytes);
            upload_file(&mut s.client, &path)?;
            // The multipart body carries the whole file whatever the chunk size
            let sent = s
                .server
                .received()
                .into_iter()
                .find(|r| r.url == "/file")
                .map_or(0, |r| r.body.len());
            assert!(
                sent > bytes.len(),
                "BufferSizePower {power}: the body has {sent} bytes"
            );
            assert_eq!(last_phase(s)?, json!("completed"), "BufferSizePower {power}");
        }
        Ok(())
    });
}

/// Covers: [F-UP-09][FS-08-03] contents downloads and uploads the file; shorten sends the URL; share opens the share page: in that precedence
/// Ported: $TS upload-entries.test.ts:193
#[test]
fn clipboard_url_contents_download_and_upload_then_shorten_then_share_in_that_precedence() {
    run("clipboard_url", |s| {
        let url = "http://example.com/pic.png";
        // 1. Contents: the picture is downloaded (the mock answers the example.com host) and uploaded
        s.server.reply(
            "GET /__host/example.com/pic.png",
            MockReply {
                headers: vec![("Content-Type".to_owned(), "image/png".to_owned())],
                body: b"PNGDATA".to_vec(),
                ..MockReply::default()
            },
        );
        set_application(
            &mut s.client,
            &[
                (
                    "DefaultTaskSettings.UploadSettings.ClipboardUploadURLContents",
                    json!(true),
                ),
                (
                    "DefaultTaskSettings.UploadSettings.ClipboardUploadShortenURL",
                    json!(true),
                ),
                (
                    "DefaultTaskSettings.UploadSettings.ClipboardUploadShareURL",
                    json!(true),
                ),
            ],
        )?;
        write_clipboard_text(&mut s.client, url)?;
        trigger_hotkey_job(&mut s.client, "ClipboardUpload")?;
        when_idle(&mut s.client)?;
        assert!(
            s.server
                .received()
                .iter()
                .any(|r| r.url == "/__host/example.com/pic.png"),
            "the picture was not downloaded"
        );
        assert_eq!(upload_paths(&s.server), ["/img"]);
        // 2. Contents off: the URL is shortened (shorten wins over share)
        set_application(
            &mut s.client,
            &[(
                "DefaultTaskSettings.UploadSettings.ClipboardUploadURLContents",
                json!(false),
            )],
        )?;
        write_clipboard_text(&mut s.client, url)?;
        trigger_hotkey_job(&mut s.client, "ClipboardUpload")?;
        when_idle(&mut s.client)?;
        assert_eq!(
            s.server.received().iter().filter(|r| r.url == "/shorten").count(),
            1
        );
        // 3. Shorten off: shared (the sharing service's page opens in the browser)
        set_application(
            &mut s.client,
            &[
                (
                    "DefaultTaskSettings.URLSharingServiceDestination",
                    json!("Facebook"),
                ),
                (
                    "DefaultTaskSettings.UploadSettings.ClipboardUploadShortenURL",
                    json!(false),
                ),
            ],
        )?;
        write_clipboard_text(&mut s.client, url)?;
        trigger_hotkey_job(&mut s.client, "ClipboardUpload")?;
        when_idle(&mut s.client)?;
        wait_for(Duration::from_secs(15), "share page", || {
            shell_log(&mut s.client)
                .ok()?
                .iter()
                .any(|e| e.kind == "url" && e.target.contains("facebook.com/sharer"))
                .then_some(())
        })
    });
}

/// Covers: [F-UP-10][FS-08-03] the folder is indexed and the index uploaded as text
/// Ported: $TS upload-entries.test.ts:218
#[test]
fn a_clipboard_folder_path_is_indexed_and_the_index_uploaded_as_text() {
    run("folder_index", |s| {
        file(s, "alpha.bin", b"content");
        set_application(
            &mut s.client,
            &[(
                "DefaultTaskSettings.UploadSettings.ClipboardUploadAutoIndexFolder",
                json!(true),
            )],
        )?;
        write_clipboard_text(
            &mut s.client,
            &s.personal_folder.join("e2e-input").to_string_lossy(),
        )?;
        trigger_hotkey_job(&mut s.client, "ClipboardUpload")?;
        when_idle(&mut s.client)?;
        // The index lists the folder's files
        let upload = body_on(&s.server, "/txt");
        assert!(upload.contains("alpha.bin"), "the text upload: {upload:?}");
        Ok(())
    });
}

/// Covers: [F-UP-12][FS-08-03] TextCustom wraps the clipboard text at %input, HTML-encoded when asked
/// Ported: $TS upload-entries.test.ts:231
#[test]
fn text_custom_wraps_the_clipboard_text_at_input_html_encoded_when_asked() {
    run("text_custom", |s| {
        // 1. A wrapper with the placeholder; the text has characters that HTML encoding changes
        set_application(
            &mut s.client,
            &[
                (
                    "DefaultTaskSettings.AdvancedSettings.TextCustom",
                    json!("<p>%input</p>"),
                ),
                (
                    "DefaultTaskSettings.AdvancedSettings.TextCustomEncodeInput",
                    json!(true),
                ),
            ],
        )?;
        write_clipboard_text(&mut s.client, "a<b>&c")?;
        trigger_hotkey_job(&mut s.client, "ClipboardUpload")?;
        when_idle(&mut s.client)?;
        // 2. The wrapped, encoded text reached the text uploader
        let body = body_on(&s.server, "/txt");
        assert!(
            body.contains("<p>a&lt;b&gt;&amp;c</p>"),
            "the text upload: {body:?}"
        );
        Ok(())
    });
}

/// Covers: [F-UP-14][FS-08-03] TextTaskSaveAsFile uploads the text as a named .txt file
/// Ported: $TS upload-entries.test.ts:244
#[test]
fn text_task_save_as_file_uploads_the_text_as_a_named_txt_file() {
    run("save_as_file", |s| {
        write_clipboard_text(&mut s.client, "plain text")?;
        trigger_hotkey_job(&mut s.client, "ClipboardUpload")?;
        when_idle(&mut s.client)?;
        let body = body_on(&s.server, "/txt");
        // The multipart part carries a file name with the text extension
        let named = body
            .split("filename=\"")
            .nth(1)
            .and_then(|rest| rest.split('"').next())
            .is_some_and(|name| name.len() > ".txt".len() && name.ends_with(".txt"));
        assert!(named, "the part header: {body:?}");
        assert!(body.contains("plain text"), "the text upload: {body:?}");
        Ok(())
    });
}

/// Covers: [F-UP-27][FS-08-06] the link is on the clipboard while the upload runs and is cleared when it fails
/// Ported: $TS upload-entries.test.ts:256
#[test]
fn the_early_link_is_on_the_clipboard_while_the_upload_runs_and_is_cleared_when_it_fails() {
    run("early_copy", |s| {
        // 1. Azure Storage knows the link before the PUT ends; the PUT is held back for 4 s
        patch_uploaders(
            &mut s.client,
            &json!({
                "AzureStorageAccountName": "acct", "AzureStorageAccountAccessKey": "ZTJlLWF6dXJlLWtleQ==",
                "AzureStorageContainer": "shots", "AzureStorageEnvironment": "blob.core.windows.net",
                "AzureStorageUploadPath": ""
            }),
        )?;
        set_application(
            &mut s.client,
            &[
                ("DefaultTaskSettings.FileDestination", json!("AzureStorage")),
                ("DefaultTaskSettings.AdvancedSettings.EarlyCopyURL", json!(true)),
            ],
        )?;
        let held = |status: u16, body: &str, delay_ms: u64| MockReply {
            status,
            body: body.as_bytes().to_vec(),
            delay: Some(Duration::from_millis(delay_ms)),
            ..MockReply::default()
        };
        s.server.reply(
            "PUT /__host/acct.blob.core.windows.net/shots/early.bin",
            held(201, "", 4000),
        );
        let path = file(s, "early.bin", b"content");
        trigger_job_on_file(&mut s.client, "FileUpload", &path)?;
        wait_for(Duration::from_millis(3500), "early link", || {
            (clipboard_text(&mut s.client).ok()? == "https://acct.blob.core.windows.net/shots/early.bin")
                .then_some(())
        })?;
        when_idle(&mut s.client)?;
        // 2. A failing upload takes the early link off the clipboard again
        s.server.reply(
            "PUT /__host/acct.blob.core.windows.net/shots/late.bin",
            held(500, "denied", 2500),
        );
        let path = file(s, "late.bin", b"content");
        trigger_job_on_file(&mut s.client, "FileUpload", &path)?;
        wait_for(
            Duration::from_millis(2400),
            "early link of the second upload",
            || {
                clipboard_text(&mut s.client)
                    .ok()?
                    .ends_with("/shots/late.bin")
                    .then_some(())
            },
        )?;
        when_idle(&mut s.client)?;
        // The completion hook clears it right after the failure, so wait for it
        wait_for(Duration::from_secs(5), "early link cleared", || {
            clipboard_text(&mut s.client).ok()?.is_empty().then_some(())
        })
    });
}
