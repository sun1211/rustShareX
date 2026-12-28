//! Upload entry windows at control level (plan P5-17; catalog 08 S-UPL-01..04, flow 08 §2-5) of `$TS`
//! `upload-entry-windows.test.ts`: the clipboard content viewer, URL upload, Shorten URL and Text upload open from their jobs and
//! menus, show what they are given, validate like the original and hand the input to the upload pipeline (verified at the mock
//! host).
//!
//! The `$TS` file has eleven `it` blocks; each is its own test. The windows are the viewports `clipboard-upload`, `url-upload`
//! (the URL upload and the Shorten URL window) and `text-upload`; their widgets carry `s-upl-<window>-<part>` ids
//! (`$TS` `clipboard-upload` is `s-upl-clipboard-upload`, `url-input` is `s-upl-url-input`, `text-count` has no id and is read by
//! its text). The window facts the control channel cannot read are NOT VERIFIED where a case names them: `window.state` of a
//! secondary window reports the title and the content size only, so the minimum size, `resizable` and `alwaysOnTop` of the
//! `$TS` `nativeWindow` and the `placeholder` and `readonly` attributes of its locators have no read path.
//!
//! The settings are the application document's own (`DefaultTaskSettings` of `ApplicationConfig.json`); no case sets the upload
//! step by `tasks.configure_upload`.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::destinations::enabled;
use sx_e2e_client::editor::{fill, put_clipboard_image};
use sx_e2e_client::harness::{read_application_config, wait_for, when_idle};
use sx_e2e_client::mock_http::MockReply;
use sx_e2e_client::service_hosts::{multipart_file_name, set_application};
use sx_e2e_client::session::{FileSession, Session};
use sx_e2e_client::upload_suites::{
    Checks, all_text, clear_clipboard, clipboard_text, has_node, job_dialog, run_upload_case, text_in,
    trigger_hotkey_job, uploads_of, use_mock_uploader, write_clipboard_text,
};

static APP: FileSession = OnceLock::new();

/// The clipboard upload window and the widget that shows it is drawn.
const CLIP: &str = "clipboard-upload";
/// The URL upload and Shorten URL window.
const URL: &str = "url-upload";
/// The text upload window.
const TEXT: &str = "text-upload";

/// The shorthand of `$TS` `beforeEach`: the mock host takes every kind and the URL is copied after upload, the viewer is on.
fn begin(s: &mut Session) -> Result<(), String> {
    when_idle(&mut s.client)?;
    use_mock_uploader(&mut s.client, &s.server)?;
    set_application(
        &mut s.client,
        &[
            ("ShowClipboardContentViewer", json!(true)),
            ("DefaultTaskSettings.AfterUploadJob", json!("CopyURLToClipboard")),
            // `$TS` also lists CopyURLToClipboard here, which is no after-capture task (it is an after-upload one, set above) and
            // which the Rust document refuses, so the list is the two real tasks
            (
                "DefaultTaskSettings.AfterCaptureJob",
                json!("SaveImageToFile, UploadImageToHost"),
            ),
        ],
    )
}

/// Runs one case after `begin`.
fn run(test: &str, body: impl FnOnce(&mut Session) -> Result<(), String>) {
    run_upload_case(
        &APP,
        env!("CARGO_BIN_EXE_sharex-desktop"),
        false,
        "upload_entry_windows",
        test,
        |s: &mut Session| {
            begin(s)?;
            body(s)
        },
    )
    .unwrap();
}

/// The title of the window `viewport` as the OS reports it (`$TS` `nativeWindow(app).title`).
fn title_of(s: &mut Session, viewport: &str) -> Result<String, String> {
    let state = s.client.call("window.state", json!({ "viewport": viewport }))?;
    Ok(state["title"].as_str().unwrap_or_default().to_owned())
}

/// Clicks the widget `id` of the window `viewport` and waits for the app to settle.
fn click(s: &mut Session, viewport: &str, id: &str) -> Result<(), String> {
    s.client
        .call("ui.clickId", json!({ "id": id, "viewport": viewport }))?;
    s.client.settle(Duration::from_secs(5))
}

/// Presses `key` in the window `viewport` and waits for the app to settle.
fn press(s: &mut Session, viewport: &str, key: &str) -> Result<(), String> {
    s.client
        .call("ui.key", json!({ "key": key, "viewport": viewport }))?;
    s.client.settle(Duration::from_secs(5))
}

/// Waits until the window `viewport` no longer draws `id` (the prompt it showed was answered).
fn wait_closed(s: &mut Session, viewport: &str, id: &str) -> Result<(), String> {
    wait_for(Duration::from_secs(10), &format!("{viewport} closed"), || {
        (!has_node(&mut s.client, viewport, id)).then_some(())
    })
}

/// The widget `id` of the window `viewport` is enabled (`$TS` `isEnabled`), `None` when it is not drawn.
fn is_enabled(s: &mut Session, viewport: &str, id: &str) -> Option<bool> {
    enabled(&s.client.inspect(viewport).ok()?, id)
}

/// Whether any text of the window `viewport` is exactly `text`.
fn shows(s: &mut Session, viewport: &str, text: &str) -> Result<bool, String> {
    Ok(all_text(&mut s.client, viewport)?.iter().any(|t| t == text))
}

/// Whether the window `viewport` draws the screen root `root` (`$TS` `getByTestId("s-upl-01").isVisible()`).
fn root_visible(s: &mut Session, viewport: &str, root: &str) -> bool {
    has_node(&mut s.client, viewport, root)
}

/// The tray row with this label at any depth, its id.
fn tray_row_id(rows: &Value, label: &str) -> Option<String> {
    // Depth-first over the rows and their children; the first label wins
    rows.as_array()?.iter().find_map(|row| {
        // The row itself, else look inside its children
        if row["label"] == label {
            row["id"].as_str().map(str::to_owned)
        } else {
            tray_row_id(&row["children"], label)
        }
    })
}

/// Clicks the tray's Upload > "Upload from clipboard" item, as the user would (`$TS` `clickTrayClipboardUpload`).
fn click_tray_clipboard_upload(s: &mut Session) -> Result<bool, String> {
    let menu = s.client.call("tray.menu", json!({}))?;
    // The Upload submenu holds the item; no such item is a failed click
    let upload = menu["items"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|row| row["label"] == "Upload");
    let id = upload.and_then(|row| tray_row_id(&row["children"], "Upload from clipboard"));
    // A found row is picked the way a native tray click arrives
    match id {
        Some(id) => s.client.call("tray.pick", json!({ "id": id })).map(|_| true),
        None => Ok(false),
    }
}

/// Covers: [S-UPL-01][F-UP-07][F-UP-11][FS-08-11] text on the clipboard: the window shows the summary with the length and the read-only text preview, and Upload sends the text
/// Ported: $TS upload-entry-windows.test.ts:44
/// NOT VERIFIED: the minimum size 480 x 380 and `resizable`, and the `readonly` attribute of the preview (`window.state` and the tree do not report them)
#[test]
fn text_on_the_clipboard_shows_the_summary_and_the_preview_and_upload_sends_it() {
    run("clipboard_text", |s| {
        write_clipboard_text(&mut s.client, "hello clipboard")?;
        job_dialog(
            &mut s.client,
            "ClipboardUploadWithContentViewer",
            CLIP,
            "s-upl-clipboard-upload",
        )?;
        let mut checks = Checks::default();
        // 1. The screen root and the window's title
        checks.is("root s-upl-01", root_visible(s, CLIP, "s-upl-01"), || {
            "not drawn".to_owned()
        });
        let title = title_of(s, CLIP)?;
        checks.eq("window title", title.as_str(), "ShareX - Clipboard upload");
        // 2. The summary and the read-only preview of the text
        let summary = shows(s, CLIP, "Clipboard content: Text, Length: 15")?;
        checks.is("summary line", summary, || {
            format!("texts: {:?}", all_text(&mut s.client, CLIP))
        });
        let preview = text_in(&mut s.client, CLIP, "s-upl-clipboard-preview-text")?;
        checks.eq("preview text", preview.as_str(), "hello clipboard");
        // 3. The job's own variant never offers "don't show again"
        let offered = has_node(&mut s.client, CLIP, "s-upl-clipboard-dontshow");
        checks.is("no don't-show box", !offered, || "the box is drawn".to_owned());
        // 4. Upload sends the text to the host
        click(s, CLIP, "s-upl-clipboard-upload")?;
        when_idle(&mut s.client)?;
        let sent = uploads_of(&s.server);
        checks.eq("uploads", sent.len(), 1);
        let body = sent
            .first()
            .map(|r| String::from_utf8_lossy(&r.body).into_owned())
            .unwrap_or_default();
        checks.is(
            "the text is in the upload",
            body.contains("hello clipboard"),
            || format!("body: {body}"),
        );
        checks.finish();
        Ok(())
    });
}

/// Covers: [S-UPL-01][F-UP-07][F-UP-11][FS-08-02][FS-08-11] a picture on the clipboard shows its size and the preview, and Upload runs it through the image task to the host
/// Ported: $TS upload-entry-windows.test.ts:62
#[test]
fn a_picture_on_the_clipboard_shows_its_size_and_the_preview_and_upload_sends_it_to_the_host() {
    run("clipboard_image", |s| {
        put_clipboard_image(s, 40, 30)?;
        job_dialog(
            &mut s.client,
            "ClipboardUploadWithContentViewer",
            CLIP,
            "s-upl-clipboard-upload",
        )?;
        let mut checks = Checks::default();
        // 1. The summary names the size and the preview draws the picture
        let summary = shows(s, CLIP, "Clipboard content: Image, Size: 40 \u{d7} 30")?;
        checks.is("summary line", summary, || {
            format!("texts: {:?}", all_text(&mut s.client, CLIP))
        });
        let preview = has_node(&mut s.client, CLIP, "s-upl-clipboard-preview-image");
        checks.is("picture preview", preview, || {
            "no s-upl-clipboard-preview-image".to_owned()
        });
        // 2. Upload runs the picture through the image task: a PNG reaches the host
        click(s, CLIP, "s-upl-clipboard-upload")?;
        wait_for(Duration::from_secs(15), "image upload", || {
            (!uploads_of(&s.server).is_empty()).then_some(())
        })?;
        when_idle(&mut s.client)?;
        let name = uploads_of(&s.server)
            .first()
            .and_then(|r| multipart_file_name(&r.body))
            .unwrap_or_default();
        checks.is("a png was uploaded", name.ends_with(".png"), || {
            format!("file name {name:?}")
        });
        // 3. Its URL is on the clipboard
        let copied = clipboard_text(&mut s.client)?;
        checks.eq(
            "the link on the clipboard",
            copied,
            format!("{}/i/shot.png", s.server.url()),
        );
        checks.finish();
        Ok(())
    });
}

/// The drawn size of the picture preview of the clipboard window: width and height of the bounds of its node, in the points
/// the tree reports. Polled until the node exists with a size (the picture is decoded on the frame after the window opens).
fn preview_size(s: &mut Session) -> Result<(f64, f64), String> {
    wait_for(Duration::from_secs(10), "the picture preview to be drawn", || {
        let tree = s.client.inspect(CLIP).ok()?;
        let node = tree["nodes"]
            .as_array()?
            .iter()
            .find(|n| n["id"].as_str() == Some("s-upl-clipboard-preview-image"))?
            .clone();
        let at = |i: usize| node["bounds"][i].as_f64();
        let (width, height) = (at(2)? - at(0)?, at(3)? - at(1)?);
        // A node without an area is the picture that is not loaded yet
        (width > 0.0 && height > 0.0).then_some((width, height))
    })
}

/// Covers: [S-UPL-01][F-UP-07][F-UP-11] a second clipboard picture opened in the same session shows its own size and its own preview
/// Gap test of the clipboard window review (no `$TS` case): the preview is drawn from one fixed egui image name that the window
/// loads again for each opening (`CLIPBOARD_PICTURE_URI`); a stale cache would keep drawing the first picture under the second
/// picture's summary line. The preview is drawn to fit its box with the picture's own shape (original: `Stretch="Uniform"`), so
/// the drawn shape tells the pictures apart: 4:3 for the first (40 x 30), 12:5 for the second (120 x 50).
#[test]
fn a_second_clipboard_picture_in_the_same_session_shows_its_own_size_and_preview() {
    run("clipboard_image_twice", |s| {
        let mut checks = Checks::default();
        // 1. The first opening: a 40 x 30 picture, summary and preview
        put_clipboard_image(s, 40, 30)?;
        job_dialog(
            &mut s.client,
            "ClipboardUploadWithContentViewer",
            CLIP,
            "s-upl-clipboard-upload",
        )?;
        let first_summary = shows(s, CLIP, "Clipboard content: Image, Size: 40 \u{d7} 30")?;
        checks.is("first summary", first_summary, || {
            format!("texts: {:?}", all_text(&mut s.client, CLIP))
        });
        let (first_w, first_h) = preview_size(s)?;
        // The preview keeps the picture's 4:3 shape
        checks.is(
            "first preview is 4:3",
            (first_w / first_h - 4.0 / 3.0).abs() < 0.02,
            || format!("preview {first_w} x {first_h}"),
        );
        // 2. Cancel closes the window and nothing is sent
        click(s, CLIP, "s-upl-clipboard-cancel")?;
        wait_closed(s, CLIP, "s-upl-clipboard-upload")?;
        // 3. The second opening: a 120 x 50 picture, new summary and a preview of the new shape and size
        put_clipboard_image(s, 120, 50)?;
        job_dialog(
            &mut s.client,
            "ClipboardUploadWithContentViewer",
            CLIP,
            "s-upl-clipboard-upload",
        )?;
        let second_summary = shows(s, CLIP, "Clipboard content: Image, Size: 120 \u{d7} 50")?;
        checks.is("second summary", second_summary, || {
            format!("texts: {:?}", all_text(&mut s.client, CLIP))
        });
        // The preview of the second picture is the second picture, not the first one drawn again
        let (second_w, second_h) = wait_for(Duration::from_secs(10), "the second preview", || {
            let size = preview_size(s).ok()?;
            ((size.0 / size.1 - 2.4).abs() < 0.02).then_some(size)
        })
        .map_err(|e| format!("{e}; first preview {first_w} x {first_h}"))?;
        checks.is(
            "second preview is 12:5",
            (second_w / second_h - 2.4).abs() < 0.02,
            || format!("preview {second_w} x {second_h}"),
        );
        // 4. Nothing was uploaded by looking at either picture
        checks.eq("uploads", uploads_of(&s.server).len(), 0);
        checks.finish();
        Ok(())
    });
}

/// Covers: [S-UPL-01][F-UP-07][F-UP-11][FS-08-11] an empty clipboard says so and Upload is disabled; Cancel and Esc upload nothing
/// Ported: $TS upload-entry-windows.test.ts:75
#[test]
fn an_empty_clipboard_says_so_and_upload_is_disabled_and_cancel_and_esc_upload_nothing() {
    run("clipboard_empty", |s| {
        clear_clipboard(&mut s.client)?;
        job_dialog(
            &mut s.client,
            "ClipboardUploadWithContentViewer",
            CLIP,
            "s-upl-clipboard-upload",
        )?;
        let mut checks = Checks::default();
        // 1. The window says the clipboard is empty and Upload is off
        let says = shows(s, CLIP, "Clipboard is empty or contains unsupported data.")?;
        checks.is("empty message", says, || {
            format!("texts: {:?}", all_text(&mut s.client, CLIP))
        });
        checks.eq(
            "Upload enabled",
            is_enabled(s, CLIP, "s-upl-clipboard-upload"),
            Some(false),
        );
        // 2. Cancel closes it
        click(s, CLIP, "s-upl-clipboard-cancel")?;
        wait_closed(s, CLIP, "s-upl-clipboard-upload")?;
        // 3. Esc on a text clipboard
        write_clipboard_text(&mut s.client, "not sent")?;
        job_dialog(
            &mut s.client,
            "ClipboardUploadWithContentViewer",
            CLIP,
            "s-upl-clipboard-upload",
        )?;
        s.client.escape_and_confirm(CLIP)?;
        when_idle(&mut s.client)?;
        checks.eq("uploads", uploads_of(&s.server).len(), 0);
        checks.finish();
        Ok(())
    });
}

/// Covers: [S-UPL-01][F-UP-07][F-UP-11][FS-08-11] the tray's Upload > Upload from clipboard asks with "Don't show this window again"; ticking it turns the viewer off (saved)
/// Ported: $TS upload-entry-windows.test.ts:89
#[test]
fn the_tray_upload_from_clipboard_offers_dont_show_again_and_ticking_it_turns_the_viewer_off() {
    run("clipboard_tray", |s| {
        write_clipboard_text(&mut s.client, "from the tray")?;
        // 1. The main-window variant opens from the tray menu and offers the box
        assert!(
            click_tray_clipboard_upload(s)?,
            "no Upload > Upload from clipboard item in the tray menu"
        );
        wait_for(Duration::from_secs(10), "the clipboard window", || {
            has_node(&mut s.client, CLIP, "s-upl-clipboard-upload").then_some(())
        })?;
        assert!(
            has_node(&mut s.client, CLIP, "s-upl-clipboard-dontshow"),
            "the main-window variant offers no \"Don't show this window again\" box"
        );
        click(s, CLIP, "s-upl-clipboard-dontshow")?;
        click(s, CLIP, "s-upl-clipboard-upload")?;
        when_idle(&mut s.client)?;
        assert_eq!(uploads_of(&s.server).len(), 1);
        wait_for(Duration::from_secs(10), "viewer setting saved", || {
            let saved = read_application_config(&s.personal_folder).ok().flatten()?;
            (saved["ShowClipboardContentViewer"] == json!(false)).then_some(())
        })?;
        // 2. With the viewer off the same entry uploads at once
        write_clipboard_text(&mut s.client, "second")?;
        assert!(
            click_tray_clipboard_upload(s)?,
            "no Upload > Upload from clipboard item in the tray menu"
        );
        wait_for(Duration::from_secs(10), "direct upload", || {
            (uploads_of(&s.server).len() == 2).then_some(())
        })?;
        when_idle(&mut s.client)
    });
}

/// Covers: [S-UPL-01][F-UP-07][FS-08-11] the ClipboardUpload hotkey job uploads directly without the window
/// Ported: $TS upload-entry-windows.test.ts:107
#[test]
fn the_clipboard_upload_hotkey_job_uploads_directly_without_the_window() {
    run("clipboard_hotkey", |s| {
        // 1. Put text on the clipboard and fire the hotkey job
        write_clipboard_text(&mut s.client, "hotkey text")?;
        trigger_hotkey_job(&mut s.client, "ClipboardUpload")?;
        wait_for(Duration::from_secs(10), "direct upload", || {
            (uploads_of(&s.server).len() == 1).then_some(())
        })?;
        when_idle(&mut s.client)?;
        // 2. No clipboard window was opened
        assert!(
            !has_node(&mut s.client, CLIP, "s-upl-clipboard-upload"),
            "the clipboard window is open"
        );
        Ok(())
    });
}

/// Covers: [S-UPL-02][F-UP-15][F-UP-16][FS-08-04][FS-08-11] the URL window is prefilled from a clipboard URL and titled, and Upload downloads the file and uploads it
/// Ported: $TS upload-entry-windows.test.ts:118
/// NOT VERIFIED: `resizable: false`, `alwaysOnTop: true` and the placeholder of the field (`window.state` and the tree do not report them)
#[test]
fn the_url_window_is_prefilled_from_a_clipboard_url_and_upload_downloads_the_file_and_uploads_it() {
    run("url_upload", |s| {
        // 1. The host serves a file to download
        s.server.reply(
            "GET /files/doc.txt",
            MockReply {
                headers: vec![("Content-Type".to_owned(), "text/plain".to_owned())],
                body: b"downloaded body".to_vec(),
                ..MockReply::default()
            },
        );
        let source = format!("{}/files/doc.txt", s.server.url());
        write_clipboard_text(&mut s.client, &source)?;
        job_dialog(&mut s.client, "UploadURL", URL, "s-upl-url-input")?;
        let mut checks = Checks::default();
        // 2. The dialog shows the source URL from the clipboard, titled "URL upload"
        checks.is("root s-upl-02", root_visible(s, URL, "s-upl-02"), || {
            "not drawn".to_owned()
        });
        let title = title_of(s, URL)?;
        checks.eq("window title", title.as_str(), "ShareX - URL upload");
        let field = text_in(&mut s.client, URL, "s-upl-url-input")?;
        checks.eq("URL field", field, source.clone());
        let action = text_in(&mut s.client, URL, "s-upl-url-submit")?;
        checks.eq("action button", action.as_str(), "Upload");
        // 3. Upload downloads the file from the host, then uploads it
        click(s, URL, "s-upl-url-submit")?;
        wait_for(Duration::from_secs(15), "download then upload", || {
            (uploads_of(&s.server).len() == 1).then_some(())
        })?;
        when_idle(&mut s.client)?;
        let sent = uploads_of(&s.server).remove(0);
        let name = multipart_file_name(&sent.body);
        let has_body = String::from_utf8_lossy(&sent.body).contains("downloaded body");
        checks.eq(
            "uploaded file",
            (name.as_deref(), has_body),
            (Some("doc.txt"), true),
        );
        checks.finish();
        Ok(())
    });
}

/// Covers: [S-UPL-02][F-UP-15][F-UP-16][FS-08-04][FS-08-11] another scheme or no URL disables Upload with the message; Enter submits only a valid URL; Esc cancels
/// Ported: $TS upload-entry-windows.test.ts:138
#[test]
fn a_typed_text_that_is_no_http_or_ftp_url_disables_upload_with_the_message_and_esc_cancels() {
    run("url_validation", |s| {
        write_clipboard_text(&mut s.client, "plain words")?;
        job_dialog(&mut s.client, "UploadURL", URL, "s-upl-url-input")?;
        let mut checks = Checks::default();
        // 1. Text that is not a URL is not prefilled
        let field = text_in(&mut s.client, URL, "s-upl-url-input")?;
        checks.eq("prefill", field.as_str(), "");
        // 2. Another scheme: the message shows and the button is off; Enter does nothing
        fill(
            &mut s.client,
            URL,
            "s-upl-url-input",
            "mailto:someone@example.com",
        )?;
        let message = shows(s, URL, "Enter a valid HTTP, HTTPS, or FTP URL.")?;
        checks.is("validation message", message, || {
            format!("texts: {:?}", all_text(&mut s.client, URL))
        });
        checks.eq(
            "Upload enabled",
            is_enabled(s, URL, "s-upl-url-submit"),
            Some(false),
        );
        press(s, URL, "Enter")?;
        let stays = has_node(&mut s.client, URL, "s-upl-url-input");
        checks.is("window stays after Enter", stays, || "closed".to_owned());
        // A window that closed on Enter took the invalid text; the rest of the case needs it open, so the failures end it here
        if !stays {
            checks.finish();
            return Ok(());
        }
        // 3. FTP is accepted
        fill(
            &mut s.client,
            URL,
            "s-upl-url-input",
            "ftp://example.com/file.bin",
        )?;
        checks.eq(
            "Upload enabled for ftp",
            is_enabled(s, URL, "s-upl-url-submit"),
            Some(true),
        );
        // 4. Esc cancels: nothing is downloaded or uploaded
        s.client.escape_and_confirm(URL)?;
        when_idle(&mut s.client)?;
        checks.eq("requests at the host", s.server.received().len(), 0);
        checks.finish();
        Ok(())
    });
}

/// Covers: [S-UPL-03][F-UP-17][FS-08-11] the Shorten URL window is titled "Shorten URL"; the shortener receives the URL and the short link is copied
/// Ported: $TS upload-entry-windows.test.ts:160
/// NOT VERIFIED: `resizable: false` and the placeholder of the field (`window.state` and the tree do not report them)
#[test]
fn the_shorten_window_is_titled_and_prefilled_and_enter_shortens_and_copies_the_short_link() {
    run("shorten", |s| {
        // 1. Put a long URL on the clipboard and open the dialog
        write_clipboard_text(&mut s.client, "https://example.com/a/very/long/url")?;
        job_dialog(&mut s.client, "ShortenURL", URL, "s-upl-url-input")?;
        let mut checks = Checks::default();
        checks.is("root s-upl-03", root_visible(s, URL, "s-upl-03"), || {
            "not drawn".to_owned()
        });
        let title = title_of(s, URL)?;
        checks.eq("window title", title.as_str(), "ShareX - Shorten URL");
        let field = text_in(&mut s.client, URL, "s-upl-url-input")?;
        checks.eq("URL field", field.as_str(), "https://example.com/a/very/long/url");
        let action = text_in(&mut s.client, URL, "s-upl-url-submit")?;
        checks.eq("action button", action.as_str(), "Shorten");
        // 2. Enter = Shorten (the field has the focus first)
        click(s, URL, "s-upl-url-input")?;
        press(s, URL, "Enter")?;
        // The shortener must receive the long URL; a missing request is a failed check, not an early end, so the window checks above still report
        let asked = wait_for(Duration::from_secs(8), "shorten request", || {
            s.server
                .received()
                .iter()
                .any(|r| r.url == "/shorten")
                .then_some(())
        });
        checks.is("the shortener got a request", asked.is_ok(), || {
            format!(
                "host saw {:?}",
                s.server
                    .received()
                    .iter()
                    .map(|r| r.url.clone())
                    .collect::<Vec<_>>()
            )
        });
        when_idle(&mut s.client)?;
        // The request body, when there was one
        let body = s
            .server
            .received()
            .into_iter()
            .find(|r| r.url == "/shorten")
            .map(|r| String::from_utf8_lossy(&r.body).into_owned())
            .unwrap_or_default();
        checks.is(
            "the long URL is in the request",
            body.contains("https://example.com/a/very/long/url"),
            || format!("body: {body:?}"),
        );
        // 3. The short link is copied
        let copied = wait_for(Duration::from_secs(5), "short URL copied", || {
            let text = clipboard_text(&mut s.client).ok()?;
            (!text.is_empty()).then_some(text)
        });
        checks.eq(
            "the short link on the clipboard",
            copied.ok(),
            Some(format!("{}/s/1", s.server.url())),
        );
        checks.finish();
        Ok(())
    });
}

/// Covers: [S-UPL-03][F-UP-17][FS-08-11] an empty box disables Shorten; Cancel sends nothing
/// Ported: $TS upload-entry-windows.test.ts:178
#[test]
fn an_empty_shorten_box_disables_shorten_and_cancel_sends_nothing() {
    run("shorten_empty", |s| {
        // 1. Empty clipboard: nothing to shorten
        clear_clipboard(&mut s.client)?;
        job_dialog(&mut s.client, "ShortenURL", URL, "s-upl-url-input")?;
        assert_eq!(
            is_enabled(s, URL, "s-upl-url-submit"),
            Some(false),
            "Shorten enabled"
        );
        // 2. Cancel closes the window and nothing reaches the host
        click(s, URL, "s-upl-url-cancel")?;
        when_idle(&mut s.client)?;
        assert_eq!(s.server.received().len(), 0);
        Ok(())
    });
}

/// Covers: [S-UPL-04][F-UP-13][FS-08-11] the text window is prefilled from the clipboard with the counter in the app language; Upload sends the edited text
/// Ported: $TS upload-entry-windows.test.ts:190
/// NOT VERIFIED: the minimum size 480 x 380 and `resizable` (`window.state` does not report them)
#[test]
fn the_text_window_is_prefilled_from_the_clipboard_with_a_counter_and_upload_sends_the_edited_text() {
    run("text_upload", |s| {
        // 1. Put text on the clipboard and open the dialog
        write_clipboard_text(&mut s.client, "abc")?;
        job_dialog(&mut s.client, "UploadText", TEXT, "s-upl-text-input")?;
        let mut checks = Checks::default();
        checks.is("root s-upl-04", root_visible(s, TEXT, "s-upl-04"), || {
            "not drawn".to_owned()
        });
        let title = title_of(s, TEXT)?;
        checks.eq("window title", title.as_str(), "ShareX - Text upload");
        let field = text_in(&mut s.client, TEXT, "s-upl-text-input").unwrap_or_default();
        checks.eq("prefill", field.as_str(), "abc");
        let count = shows(s, TEXT, "3 character(s)")?;
        checks.is("counter", count, || {
            format!("texts: {:?}", all_text(&mut s.client, TEXT))
        });
        // 2. A long text groups the digits (English: comma)
        fill(&mut s.client, TEXT, "s-upl-text-input", &"x".repeat(1234))?;
        let grouped = shows(s, TEXT, "1,234 character(s)")?;
        checks.is("grouped counter", grouped, || {
            format!("texts: {:?}", all_text(&mut s.client, TEXT))
        });
        // 3. Upload sends the edited text
        fill(&mut s.client, TEXT, "s-upl-text-input", "edited text")?;
        click(s, TEXT, "s-upl-text-upload")?;
        wait_for(Duration::from_secs(15), "text upload", || {
            (uploads_of(&s.server).len() == 1).then_some(())
        })?;
        when_idle(&mut s.client)?;
        let body = uploads_of(&s.server)
            .first()
            .map(|r| String::from_utf8_lossy(&r.body).into_owned())
            .unwrap_or_default();
        checks.is(
            "the edited text is in the upload",
            body.contains("edited text"),
            || format!("body: {body}"),
        );
        checks.finish();
        Ok(())
    });
}

/// Covers: [S-UPL-04][F-UP-13][FS-08-11] empty text disables Upload; Cancel and Esc send nothing
/// Ported: $TS upload-entry-windows.test.ts:208
#[test]
fn empty_text_disables_upload_and_cancel_and_esc_send_nothing() {
    run("text_empty", |s| {
        // 1. Empty clipboard: nothing to upload
        clear_clipboard(&mut s.client)?;
        job_dialog(&mut s.client, "UploadText", TEXT, "s-upl-text-input")?;
        let mut checks = Checks::default();
        let field = text_in(&mut s.client, TEXT, "s-upl-text-input").unwrap_or_default();
        checks.eq("prefill", field.as_str(), "");
        checks.eq(
            "Upload enabled",
            is_enabled(s, TEXT, "s-upl-text-upload"),
            Some(false),
        );
        // 2. Cancel closes the window; a typed text is dropped by Esc
        click(s, TEXT, "s-upl-text-cancel")?;
        wait_closed(s, TEXT, "s-upl-text-input")?;
        job_dialog(&mut s.client, "UploadText", TEXT, "s-upl-text-input")?;
        fill(&mut s.client, TEXT, "s-upl-text-input", "typed")?;
        s.client.escape_and_confirm(TEXT)?;
        when_idle(&mut s.client)?;
        checks.eq("uploads", uploads_of(&s.server).len(), 0);
        checks.finish();
        Ok(())
    });
}
