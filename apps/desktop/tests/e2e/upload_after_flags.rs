//! After-upload steps on the real app (flow 08 §7, F-UP-32..37, FS-08-07) of `$TS` `upload-after-flags.test.ts`: a capture
//! uploads to the mock host, then each flag acts on the returned link: shorten, share, copy, open, QR code, after the URL rewrites
//! (regex, force HTTPS, auto-shorten by length).
//!
//! The `$TS` file has eight `it` blocks; each is its own test. The settings are the application document's own (the jobs follow
//! `DefaultTaskSettings` of `ApplicationConfig.json`), in the spelling of the Rust documents: `afterUploadJob` is
//! `DefaultTaskSettings.AfterUploadJob`, `uploadSettings.urlRegexReplace` is `DefaultTaskSettings.UploadSettings.URLRegexReplace`,
//! `advancedSettings.resultForceHTTPS` is `DefaultTaskSettings.AdvancedSettings.ResultForceHTTPS`, and so on. No case sets the
//! upload step by `tasks.configure_upload` or the pipeline by `tasks.configure_pipeline`: `$TS` does not either.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::harness::{trigger_job, wait_for, when_idle};
use sx_e2e_client::mock_http::MockServer;
use sx_e2e_client::pipeline::{read_clipboard, shell_log};
use sx_e2e_client::service_hosts::{decode_uri_component, set_application};
use sx_e2e_client::session::{FileSession, Session};
use sx_e2e_client::upload_suites::{run_upload_case, use_mock_uploader};

static APP: FileSession = OnceLock::new();

/// The address the mock host answers an upload with (`$TS` `uploaded()`).
fn uploaded(server: &MockServer) -> String {
    format!("{}/i/shot.png", server.url())
}

/// The address the mock host answers a shorten request with (`$TS` `shortened()`).
fn shortened(server: &MockServer) -> String {
    format!("{}/s/1", server.url())
}

/// Makes the mock host take the picture; each case sets only the after-upload flags and the rewrites under test (`$TS`
/// `beforeEach`).
fn begin(s: &mut Session) -> Result<(), String> {
    when_idle(&mut s.client)?;
    use_mock_uploader(&mut s.client, &s.server)?;
    set_application(
        &mut s.client,
        &[
            ("ShowLargeFileSizeWarning", json!(0)),
            ("ShowMultiUploadWarning", json!(false)),
            ("DisableUpload", json!(false)),
            ("ShowClipboardContentViewer", json!(false)),
            (
                "DefaultTaskSettings.AfterCaptureJob",
                json!("SaveImageToFile, UploadImageToHost"),
            ),
            ("DefaultTaskSettings.AfterUploadJob", json!("None")),
            (
                "DefaultTaskSettings.URLSharingServiceDestination",
                json!("Facebook"),
            ),
            (
                "DefaultTaskSettings.UploadSettings.NameFormatPattern",
                json!("shot"),
            ),
            (
                "DefaultTaskSettings.UploadSettings.NameFormatPatternActiveWindow",
                json!(""),
            ),
            ("DefaultTaskSettings.UploadSettings.URLRegexReplace", json!(false)),
            (
                "DefaultTaskSettings.UploadSettings.URLRegexReplacePattern",
                json!("^https?://(.+)$"),
            ),
            (
                "DefaultTaskSettings.UploadSettings.URLRegexReplaceReplacement",
                json!("https://$1"),
            ),
            (
                "DefaultTaskSettings.ImageSettings.FileExistAction",
                json!("UniqueName"),
            ),
            (
                "DefaultTaskSettings.AdvancedSettings.ResultForceHTTPS",
                json!(false),
            ),
            (
                "DefaultTaskSettings.AdvancedSettings.AutoShortenURLLength",
                json!(0),
            ),
        ],
    )
}

/// Runs one case after `begin`.
fn run(test: &str, body: impl FnOnce(&mut Session) -> Result<(), String>) {
    run_upload_case(
        &APP,
        env!("CARGO_BIN_EXE_sharex-desktop"),
        true,
        "upload_after_flags",
        test,
        |s: &mut Session| {
            begin(s)?;
            body(s)
        },
    )
    .unwrap();
}

/// Sets the after-upload flags, takes one capture and waits for the queue (`$TS` `uploadWith`).
fn upload_with(s: &mut Session, flags: &str) -> Result<(), String> {
    set_application(
        &mut s.client,
        &[("DefaultTaskSettings.AfterUploadJob", json!(flags))],
    )?;
    trigger_job(&mut s.client, "jobs.run", json!({ "job": "PrintScreen" }))?;
    when_idle(&mut s.client)
}

/// The text the clipboard holds, empty when it holds none (`$TS` `readClipboard().text`).
fn clipboard_text(s: &mut Session) -> Result<String, String> {
    Ok(read_clipboard(&mut s.client)?.text.unwrap_or_default())
}

/// The URLs the launcher fake was asked to open, in order, percent-decoded.
fn opened_urls(s: &mut Session) -> Result<Vec<String>, String> {
    Ok(shell_log(&mut s.client)?
        .into_iter()
        .filter(|c| c.kind == "url")
        .map(|c| c.target)
        .collect())
}

/// The share page the browser was sent to (`$TS` `shareTarget`): waits for the first URL of the Facebook sharer.
fn share_target(s: &mut Session) -> Result<String, String> {
    wait_for(Duration::from_secs(15), "share page", || {
        opened_urls(s)
            .ok()?
            .into_iter()
            .find(|u| u.contains("facebook.com/sharer"))
    })
}

/// Covers: [F-UP-34][FS-08-07] CopyURLToClipboard copies the uploaded link
/// Ported: $TS upload-after-flags.test.ts:47
#[test]
fn copy_url_to_clipboard_copies_the_uploaded_link() {
    run("copy", |s| {
        upload_with(s, "CopyURLToClipboard")?;
        assert_eq!(clipboard_text(s)?, uploaded(&s.server));
        Ok(())
    });
}

/// Covers: [F-UP-34][FS-08-07] FR-21 (ADR 0023): a workflow that owns its after-upload tasks runs them for its capture, and a run
/// with no workflow of its own keeps the defaults' (none here)
#[test]
fn a_workflow_with_its_own_after_upload_tasks_runs_them_and_the_default_run_does_not() {
    run("workflow after upload", |s| {
        // 1. The default run uploads and does nothing after it: the clipboard never holds the link
        trigger_job(&mut s.client, "jobs.run", json!({ "job": "PrintScreen" }))?;
        when_idle(&mut s.client)?;
        assert_ne!(
            clipboard_text(s)?,
            uploaded(&s.server),
            "the default run copied the link"
        );
        // 2. A workflow with its own after-upload job (copy the link) and the defaults' after-capture tasks
        trigger_job(
            &mut s.client,
            "jobs.run",
            json!({ "job": "PrintScreen", "taskSettings": {
                "UseDefaultAfterCaptureJob": true,
                "UseDefaultAfterUploadJob": false,
                "AfterUploadJob": "CopyURLToClipboard",
            } }),
        )?;
        when_idle(&mut s.client)?;
        assert_eq!(clipboard_text(s)?, uploaded(&s.server));
        Ok(())
    });
}

/// Covers: [F-UP-32][FS-08-07] UseURLShortener sends the link to the shortener and copies the short link
/// Ported: $TS upload-after-flags.test.ts:54
#[test]
fn use_url_shortener_sends_the_link_to_the_shortener_and_copies_the_short_link() {
    run("shorten", |s| {
        upload_with(s, "UseURLShortener, CopyURLToClipboard")?;
        assert_eq!(clipboard_text(s)?, shortened(&s.server));
        // The shortener received the long link
        let request = s
            .server
            .received()
            .into_iter()
            .find(|r| r.url == "/shorten")
            .expect("the shortener got a request");
        assert!(
            String::from_utf8_lossy(&request.body).contains(&uploaded(&s.server)),
            "the shortener's body: {}",
            String::from_utf8_lossy(&request.body)
        );
        Ok(())
    });
}

/// Covers: [F-UP-33][FS-08-07] ShareURL opens the sharing service's page with the link; after shortening it carries the short link
/// Ported: $TS upload-after-flags.test.ts:64
#[test]
fn share_url_opens_the_sharing_page_with_the_link_and_after_shortening_with_the_short_link() {
    run("share", |s| {
        // 1. Share alone: the uploaded link
        upload_with(s, "ShareURL")?;
        let first = decode_uri_component(&share_target(s)?);
        assert!(first.contains(&uploaded(&s.server)), "share page: {first}");
        // 2. Shorten then share: the share page gets the short link (shortening runs before sharing)
        upload_with(s, "UseURLShortener, ShareURL")?;
        let targets: Vec<String> = opened_urls(s)?
            .into_iter()
            .filter(|u| u.contains("facebook.com/sharer"))
            .map(|u| decode_uri_component(&u))
            .collect();
        let last = targets.last().expect("a share page was opened");
        assert!(last.contains(&shortened(&s.server)), "share pages: {targets:?}");
        Ok(())
    });
}

/// Covers: [F-UP-35][FS-08-07] OpenURL opens the uploaded link in the browser
/// Ported: $TS upload-after-flags.test.ts:76
#[test]
fn open_url_opens_the_uploaded_link_in_the_browser() {
    run("open", |s| {
        // The launcher fake records the link the browser was asked to open
        upload_with(s, "OpenURL")?;
        let opened = opened_urls(s)?;
        assert!(
            opened.contains(&uploaded(&s.server)),
            "the launcher got {opened:?}"
        );
        Ok(())
    });
}

/// Covers: [F-UP-36][FS-08-07] ShowQRCode opens the QR code window for the uploaded link
/// Ported: $TS upload-after-flags.test.ts:83
#[test]
fn show_qr_code_opens_the_qr_code_window_for_the_uploaded_link() {
    run("qr", |s| {
        upload_with(s, "ShowQRCode")?;
        // The window is the viewport `qr-code`; it has a tree once it is drawn
        wait_for(Duration::from_secs(15), "QR code window", || {
            s.client.inspect("qr-code").ok().map(|_| ())
        })
    });
}

/// Covers: [F-UP-37][FS-08-07] the URL regex rewrites the link before it is copied
/// Ported: $TS upload-after-flags.test.ts:90
#[test]
fn the_url_regex_rewrites_the_link_before_it_is_copied() {
    run("regex", |s| {
        // The pattern turns `/i/` into `/img/` in the link the host answered
        set_application(
            &mut s.client,
            &[
                ("DefaultTaskSettings.UploadSettings.URLRegexReplace", json!(true)),
                (
                    "DefaultTaskSettings.UploadSettings.URLRegexReplacePattern",
                    json!("/i/"),
                ),
                (
                    "DefaultTaskSettings.UploadSettings.URLRegexReplaceReplacement",
                    json!("/img/"),
                ),
            ],
        )?;
        upload_with(s, "CopyURLToClipboard")?;
        assert_eq!(clipboard_text(s)?, uploaded(&s.server).replace("/i/", "/img/"));
        Ok(())
    });
}

/// Covers: [F-UP-37][FS-08-07] ResultForceHTTPS turns http into https
/// Ported: $TS upload-after-flags.test.ts:96
#[test]
fn result_force_https_turns_http_into_https() {
    run("https", |s| {
        // The host's link starts with http://, which the option turns into https://
        set_application(
            &mut s.client,
            &[(
                "DefaultTaskSettings.AdvancedSettings.ResultForceHTTPS",
                json!(true),
            )],
        )?;
        upload_with(s, "CopyURLToClipboard")?;
        assert_eq!(
            clipboard_text(s)?,
            uploaded(&s.server).replace("http://", "https://")
        );
        Ok(())
    });
}

/// Covers: [F-UP-37][FS-08-07] AutoShortenURLLength shortens a link longer than the limit and leaves a shorter one
/// Ported: $TS upload-after-flags.test.ts:102
#[test]
fn auto_shorten_url_length_shortens_a_longer_link_and_keeps_a_shorter_one() {
    run("auto_shorten", |s| {
        // 1. The link is longer than 10 characters: shortened without the flag
        set_application(
            &mut s.client,
            &[(
                "DefaultTaskSettings.AdvancedSettings.AutoShortenURLLength",
                json!(10),
            )],
        )?;
        upload_with(s, "CopyURLToClipboard")?;
        assert_eq!(clipboard_text(s)?, shortened(&s.server));
        // 2. A limit above the link's length keeps it
        set_application(
            &mut s.client,
            &[(
                "DefaultTaskSettings.AdvancedSettings.AutoShortenURLLength",
                json!(500),
            )],
        )?;
        upload_with(s, "CopyURLToClipboard")?;
        assert_eq!(clipboard_text(s)?, uploaded(&s.server));
        Ok(())
    });
}
