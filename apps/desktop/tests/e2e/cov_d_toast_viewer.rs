//! Port of `$TS` `cov-d-toast-viewer.test.ts` (plan B-15, card R5-19): the toast thumbnail and the viewer stage.
//! The toast case uploads a picture to the mock host (`SHAREX_E2E_UPLOAD_SERVER`, C5) and reads the toast window's tree; the
//! viewer case drives the real viewer window (B-28).
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::editor::{run, text_of, write_png};
use sx_e2e_client::harness::{trigger_job, wait_for, when_idle};
use sx_e2e_client::main_window::tasks_of;
use sx_e2e_client::pipeline::configure_pipeline;
use sx_e2e_client::service_hosts::set_application;
use sx_e2e_client::session::{FileSession, SessionOptions, run_test};
use sx_e2e_client::upload_suites::{run_upload_case, trigger_job_on_file, use_mock_uploader};

/// The app under test.
const APP: &str = env!("CARGO_BIN_EXE_sharex-desktop");

/// Covers: [S-VIEW-01][F-VIEW-01] holds the picture; the wheel over the stage steps to the next picture of the folder
#[test]
fn holds_the_picture_the_wheel_over_the_stage_steps_to_the_next_picture_of_the_folder() {
    run(APP, |s| {
        // 1. Two pictures of different sizes in one folder; the viewer opens on the first
        let folder = s.personal_folder.join("viewer-stage");
        write_png(&folder.join("a.png"), 40, 20, [0x90, 0x90, 0x90, 0xff])?;
        write_png(&folder.join("b.png"), 60, 30, [0x90, 0x90, 0x90, 0xff])?;
        trigger_job(
            &mut s.client,
            "viewer.open",
            json!({ "file": folder.join("a.png").to_string_lossy() }),
        )?;
        let wait_status = |s: &mut sx_e2e_client::session::Session, text: &str| {
            wait_for(Duration::from_secs(15), text, || {
                text_of(&mut s.client, "viewer", "viewer-status")
                    .starts_with(text)
                    .then_some(())
            })
        };
        wait_status(s, "1 / 2  |  a.png  |  40 × 20")?;
        // 2. A wheel turn down over the stage steps to the next picture of the folder
        let state = s.client.call("viewer.probe", json!({}))?;
        let (x, y) = (
            state["window"][2].as_f64().unwrap_or(400.0) / 2.0,
            state["window"][3].as_f64().unwrap_or(300.0) / 2.0,
        );
        s.client.call(
            "ui.wheel",
            json!({ "x": x, "y": y, "dy": -100.0, "viewport": "viewer" }),
        )?;
        wait_status(s, "2 / 2  |  b.png  |  60 × 30")
    });
}

/// The upload case's app: the mock host answers the uploads.
static UPLOADS: FileSession = OnceLock::new();

/// The size of the picture the toast window draws: its node of the role Image (`[x0, y0, x1, y1]` bounds), `None` while none is drawn.
fn toast_picture_size(tree: &Value) -> Option<(f64, f64)> {
    tree["nodes"].as_array()?.iter().find_map(|n| {
        let bounds = n["bounds"].as_array()?;
        // Only the picture of the toast is a node of this role
        (n["role"] == "Image").then_some((
            bounds[2].as_f64()? - bounds[0].as_f64()?,
            bounds[3].as_f64()? - bounds[1].as_f64()?,
        ))
    })
}

/// Covers: [S-SHELL-08][F-TASK-07] the completion toast of an uploaded picture shows the picture as its thumbnail
/// Ported: $TS cov-d-toast-viewer.test.ts:42
/// NOT VERIFIED: the decoded size 64 x 32 of the thumbnail (the toast tree gives the picture node's size on screen, not the decoded
/// pixels); the 2:1 shape of the picture is checked instead
#[test]
fn the_completion_toast_of_an_uploaded_picture_shows_the_picture_as_its_thumbnail() {
    run_upload_case(
        &UPLOADS,
        APP,
        true,
        "cov_d_toast_viewer",
        "toast thumbnail",
        |s| {
            // 1. `$TS` `beforeEach`: the upload answers with a link; a long toast that stays for the test
            when_idle(&mut s.client)?;
            use_mock_uploader(&mut s.client, &s.server)?;
            configure_pipeline(&mut s.client, &s.personal_folder, &json!({ "showToast": true }))?;
            set_application(
                &mut s.client,
                &[
                    ("ShowLargeFileSizeWarning", json!(0)),
                    ("ShowMultiUploadWarning", json!(false)),
                    ("DisableUpload", json!(false)),
                    (
                        "DefaultTaskSettings.AfterCaptureJob",
                        json!("SaveImageToFile, UploadImageToHost"),
                    ),
                    ("DefaultTaskSettings.AfterUploadJob", json!("None")),
                    (
                        "DefaultTaskSettings.GeneralSettings.ShowToastNotificationAfterTaskCompleted",
                        json!(true),
                    ),
                    (
                        "DefaultTaskSettings.GeneralSettings.ToastWindowDuration",
                        json!(60),
                    ),
                    (
                        "DefaultTaskSettings.GeneralSettings.ToastWindowFadeDuration",
                        json!(0),
                    ),
                    (
                        "DefaultTaskSettings.GeneralSettings.ToastWindowAutoHide",
                        json!(false),
                    ),
                    (
                        "DefaultTaskSettings.GeneralSettings.DisableNotificationsOnFullscreen",
                        json!(false),
                    ),
                ],
            )?;
            // 2. Upload a real picture
            let file = s.personal_folder.join("toast-inputs").join("thumb.png");
            write_png(&file, 64, 32, [0x90, 0x90, 0x90, 0xff])?;
            trigger_job_on_file(&mut s.client, "FileUpload", &file)?;
            // The app is never idle while the toast stays (it repaints for its image), so the task's end is what is awaited
            wait_for(Duration::from_secs(30), "the upload to complete", || {
                let tasks = tasks_of(&mut s.client).ok()?;
                (tasks.len() == 1 && tasks[0]["phase"] == "completed").then_some(())
            })?;
            // 3. The toast loads the thumbnail after it shows; it ends up drawn as a picture with the 2:1 shape of the 64 x 32 file
            let shape = |tree: &Value| toast_picture_size(tree).map(|(w, h)| w / h);
            let drawn = wait_for(Duration::from_secs(15), "the toast's picture", || {
                let tree = s.client.inspect("toast").ok()?;
                shape(&tree).filter(|ratio| (ratio - 2.0).abs() < 0.01)
            });
            assert!(
                drawn.is_ok(),
                "the toast's picture is not drawn with the shape 2:1, picture {:?}, toast texts {:?}",
                s.client
                    .inspect("toast")
                    .ok()
                    .and_then(|t| toast_picture_size(&t)),
                s.client
                    .inspect("toast")
                    .map(|t| sx_e2e_client::screens::texts_in(&t))
            );
            Ok(())
        },
    )
    .unwrap();
}

/// The app of the window-size case: its own launch, no uploads.
static TOAST_APP: FileSession = OnceLock::new();

/// The size of the toast's OS window in points: its screenshot's pixels (the PNG header holds them) over the scale the app states.
/// The card's own bounds are not used: they grow with the button row even when the window does not.
fn toast_window_size(client: &mut sx_e2e_client::client::Client) -> Option<(f64, f64)> {
    let (png, scale) = client.screenshot_scaled("toast").ok()?;
    // A PNG starts with 8 bytes of signature, the IHDR chunk header (8 bytes), then the width and the height, 4 bytes each
    let (w, h) = (png.get(16..20)?, png.get(20..24)?);
    let px = |b: &[u8]| f64::from(u32::from_be_bytes([b[0], b[1], b[2], b[3]]));
    Some((px(w) / scale, px(h) / scale))
}

/// Covers: [UI-S-03-03][S-SHELL-08] the toast window is the card, 400 x 68; while the pointer is over a toast that has buttons
/// the window is 35 points higher for the button row, and back to 400 x 68 when the pointer leaves
#[test]
fn the_toast_is_400_by_68_and_its_window_grows_by_the_button_row_while_hovered() {
    run_test(
        &TOAST_APP,
        &SessionOptions {
            app: APP.into(),
            ..SessionOptions::default()
        },
        "cov_d_toast_viewer",
        "toast window size",
        |s| {
            when_idle(&mut s.client)?;
            // 1. A toast of an image file (it has the default buttons), shown for a long time and without a fade
            let file = s.personal_folder.join("toast-inputs").join("size.png");
            write_png(&file, 64, 32, [0x90, 0x90, 0x90, 0xff])?;
            trigger_job(
                &mut s.client,
                "notifications.show",
                json!({
                    "context": {
                        "title": "ShareX",
                        "text": "Unable to find a window with specified window title",
                        "filePath": file.to_string_lossy(),
                        "isImageFile": true,
                    },
                    "settings": { "toastWindowDuration": 60.0, "toastWindowFadeDuration": 0.0 },
                }),
            )?;
            let size_is = |s: &mut sx_e2e_client::session::Session, height: f64| {
                wait_for(Duration::from_secs(15), "the toast window's size", || {
                    toast_window_size(&mut s.client)
                        .filter(|(w, h)| (*w - 400.0).abs() < 1.0 && (*h - height).abs() < 1.0)
                })
            };
            // 2. Unhovered the window is the card alone: 400 x 68
            size_is(s, 68.0)?;
            // 3. The pointer over the card adds the button row: 400 x 103
            s.client
                .call("ui.hover", json!({ "x": 200.0, "y": 30.0, "viewport": "toast" }))?;
            size_is(s, 103.0)?;
            // 4. The pointer away from the window brings it back to 400 x 68
            s.client
                .call("ui.hover", json!({ "x": -50.0, "y": -50.0, "viewport": "toast" }))?;
            size_is(s, 68.0).map(|_| ())
        },
    )
    .unwrap();
}

/// Covers: [S-SHELL-08][UI-S-03-03] owner review 2026-12-28 #12: a long message is drawn whole: the real window grows with its lines and no
/// text of it ends in an ellipsis; the next short toast is 400 x 68 again
#[test]
fn a_long_toast_message_is_shown_whole() {
    run_test(
        &TOAST_APP,
        &SessionOptions {
            app: APP.into(),
            ..SessionOptions::default()
        },
        "cov_d_toast_viewer",
        "long toast message",
        |s| {
            when_idle(&mut s.client)?;
            // 1. The sentence of an upload without settings, about 100 characters: two lines
            let text = "Dropbox configuration is invalid or missing. Please check Destination settings window to configure it.";
            // The long one, then a short one in the same window
            for (message, height) in [(text, 86.0), ("Done", 68.0)] {
                trigger_job(
                    &mut s.client,
                    "notifications.show_tip",
                    json!({
                        "text": message,
                        "settings": { "toastWindowDuration": 60.0, "toastWindowFadeDuration": 0.0 },
                    }),
                )?;
                wait_for(Duration::from_secs(15), &format!("{height} points for `{message}`"), || {
                    toast_window_size(&mut s.client)
                        .filter(|(w, h)| (*w - 400.0).abs() < 1.0 && (*h - height).abs() < 1.0)
                })?;
                // 2. What is drawn is the message itself
                let tree = s.client.inspect("toast")?;
                let drawn = sx_e2e_client::screens::texts_in(&tree);
                assert!(drawn.iter().any(|t| t == message), "{drawn:?}");
                assert!(!drawn.iter().any(|t| t.ends_with('\u{2026}')), "{drawn:?}");
            }
            Ok(())
        },
    )
    .unwrap();
}
