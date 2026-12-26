//! Port of `$TS` `task-toast-actions.test.ts` (flow 07 §3/§7, flow 16 §1; F-TASK-07, F-TASK-11, F-TASK-13..24, FS-16-01..03):
//! the completion toast of an upload and the twelve actions that run from its buttons. The toast is the real toast
//! window: its labels and buttons are read from its tree, a button is pressed with the pointer, and the effects are
//! read from the clipboard, launcher and sound fakes, the task list, the open windows and the disk.
//!
//! Cases that need something outside this suite are listed in `E2E-REPORT.md` (section `task-toast-actions`).
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::editor::wait_probe as wait_editor;
use sx_e2e_client::harness::{trigger_job, wait_for};
use sx_e2e_client::main_window::tasks_of;
use sx_e2e_client::mock_http::MockReply;
use sx_e2e_client::pin::{probe as pin_probe, wait_new_pin};
use sx_e2e_client::pipeline::{read_clipboard, shell_log};
use sx_e2e_client::session::{FileSession, SessionOptions, run_test};

#[path = "task_support.rs"]
mod task_support;
use task_support::{
    ALL_ACTIONS, FILE_ROUTE, IMG_ROUTE, begin, begin_with, button_id, click_action, complete_upload,
    hover_toast, input_file, raise_tip, red_png, set, toast_buttons, toast_tree, unique, upload_file,
    wait_tasks_completed, wait_toast_closed, wait_toast_text,
};

static APP: FileSession = OnceLock::new();

/// The app launch of this file.
fn options() -> SessionOptions {
    task_support::options(env!("CARGO_BIN_EXE_sharex-desktop"))
}

/// Covers: [F-TASK-07][FS-07-09] the toast text is BalloonTipContentFormat applied to the result
#[test]
fn f_task_07_the_toast_text_is_balloon_tip_content_format_applied_to_the_result() {
    run_test(&APP, &options(), "task_toast_actions", "balloon format", |s| {
        begin(s)?;
        // 1. A format with literal text around the result token
        set(
            s,
            &[(
                "DefaultTaskSettings.AdvancedSettings.BalloonTipContentFormat",
                json!("Done: $result"),
            )],
        )?;
        // 2. The upload's toast shows the formatted text with the link in it
        let file = red_png(s, &unique("toast", "png"));
        upload_file(s, &file)?;
        let url = format!("{}/out/img", s.server.url());
        let texts = wait_toast_text(s, &format!("Done: {url}"))?;
        // 3. No label is the bare link: the format replaced the result, it was not shown next to it
        assert!(!texts.contains(&url), "{texts:?}");
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-TASK-11] an informational tip is a toast with the default title
#[test]
fn f_task_11_an_informational_tip_is_a_toast_with_the_default_title() {
    run_test(&APP, &options(), "task_toast_actions", "tip title", |s| {
        begin(s)?;
        // 1. A tip is raised without a title
        raise_tip(s, "Custom window not found")?;
        // 2. The toast shows the text under the application title
        let texts = wait_toast_text(s, "Custom window not found")?;
        assert!(texts.iter().any(|t| t == "ShareX"), "{texts:?}");
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-TASK-13][FS-16-01] CloseNotification closes the toast
#[test]
fn f_task_13_close_notification_closes_the_toast() {
    run_test(&APP, &options(), "task_toast_actions", "close", |s| {
        // 1. An upload's toast with every button, then a press of Close
        begin_with(s, &["CloseNotification"])?;
        complete_upload(s)?;
        click_action(s, "CloseNotification")?;
        // 2. The feature holds no toast any more and its window is gone
        wait_toast_closed(s)
    })
    .unwrap();
}

/// Covers: [F-TASK-14][FS-16-01] AnnotateImage opens the file in the editor
#[test]
fn f_task_14_annotate_image_opens_the_file_in_the_editor() {
    run_test(&APP, &options(), "task_toast_actions", "annotate", |s| {
        begin_with(s, &["AnnotateImage"])?;
        complete_upload(s)?;
        click_action(s, "AnnotateImage")?;
        // The editor window holds the 4 x 4 picture of the file
        wait_editor(&mut s.client, "the editor with the picture", |p| {
            p["hasPicture"] == true && p["width"] == 4 && p["height"] == 4
        })
        .map(|_| ())
    })
    .unwrap();
}

/// Covers: [F-TASK-15][FS-16-01] CopyImageToClipboard puts the picture on the clipboard
#[test]
fn f_task_15_copy_image_to_clipboard_puts_the_picture_on_the_clipboard() {
    run_test(&APP, &options(), "task_toast_actions", "copy image", |s| {
        begin_with(s, &["CopyImageToClipboard"])?;
        complete_upload(s)?;
        click_action(s, "CopyImageToClipboard")?;
        // The clipboard holds the 4 x 4 picture of the file
        let clip = wait_for(Duration::from_secs(10), "an image on the clipboard", || {
            read_clipboard(&mut s.client).ok().filter(|c| c.has_image)
        })?;
        assert_eq!(clip.image_size, Some((4, 4)));
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-TASK-16][FS-16-01] CopyFile puts the file on the clipboard
#[test]
fn f_task_16_copy_file_puts_the_file_on_the_clipboard() {
    run_test(&APP, &options(), "task_toast_actions", "copy file", |s| {
        // 1. An upload's toast, then a press of Copy file
        begin_with(s, &["CopyFile"])?;
        let done = complete_upload(s)?;
        click_action(s, "CopyFile")?;
        // 2. The clipboard lists the uploaded file
        let want = done.file.to_string_lossy().into_owned();
        wait_for(Duration::from_secs(10), "the file on the clipboard", || {
            read_clipboard(&mut s.client)
                .ok()
                .filter(|c| c.files.contains(&want))
        })
        .map(|_| ())
    })
    .unwrap();
}

/// Covers: [F-TASK-17][FS-16-01] CopyFilePath copies the path as text
#[test]
fn f_task_17_copy_file_path_copies_the_path_as_text() {
    run_test(&APP, &options(), "task_toast_actions", "copy path", |s| {
        // 1. An upload's toast, then a press of Copy file path
        begin_with(s, &["CopyFilePath"])?;
        let done = complete_upload(s)?;
        click_action(s, "CopyFilePath")?;
        // 2. The clipboard text is exactly the path
        let want = done.file.to_string_lossy().into_owned();
        wait_for(Duration::from_secs(10), "the path on the clipboard", || {
            read_clipboard(&mut s.client)
                .ok()
                .filter(|c| c.text.as_deref() == Some(want.as_str()))
        })
        .map(|_| ())
    })
    .unwrap();
}

/// Covers: [F-TASK-18][FS-16-01] CopyUrl copies the link
#[test]
fn f_task_18_copy_url_copies_the_link() {
    run_test(&APP, &options(), "task_toast_actions", "copy url", |s| {
        // 1. An upload's toast, then a press of Copy URL
        begin_with(s, &["CopyUrl"])?;
        let done = complete_upload(s)?;
        click_action(s, "CopyUrl")?;
        // 2. The clipboard text is exactly the link the host answered
        wait_for(Duration::from_secs(10), "the link on the clipboard", || {
            read_clipboard(&mut s.client)
                .ok()
                .filter(|c| c.text.as_deref() == Some(done.url.as_str()))
        })
        .map(|_| ())
    })
    .unwrap();
}

/// Whether the launcher fake recorded a `kind` call for `target`.
fn launched(s: &mut sx_e2e_client::session::Session, kind: &str, target: &str) -> bool {
    shell_log(&mut s.client)
        .unwrap_or_default()
        .iter()
        .any(|c| c.kind == kind && c.target == target)
}

/// Covers: [F-TASK-19][FS-16-01] OpenFile opens the file with the system
#[test]
fn f_task_19_open_file_opens_the_file_with_the_system() {
    run_test(&APP, &options(), "task_toast_actions", "open file", |s| {
        // 1. An upload's toast, then a press of Open file
        begin_with(s, &["OpenFile"])?;
        let done = complete_upload(s)?;
        click_action(s, "OpenFile")?;
        // 2. The launcher was asked to open the file
        let want = done.file.to_string_lossy().into_owned();
        wait_for(Duration::from_secs(10), "the file opened", || {
            launched(s, "path", &want).then_some(())
        })
    })
    .unwrap();
}

/// Covers: [F-TASK-20][FS-16-01] OpenFolder reveals the file in its folder
#[test]
fn f_task_20_open_folder_reveals_the_file_in_its_folder() {
    run_test(&APP, &options(), "task_toast_actions", "open folder", |s| {
        // 1. An upload's toast, then a press of Open folder
        begin_with(s, &["OpenFolder"])?;
        let done = complete_upload(s)?;
        click_action(s, "OpenFolder")?;
        // 2. The launcher was asked to reveal the file
        let want = done.file.to_string_lossy().into_owned();
        wait_for(Duration::from_secs(10), "the file revealed", || {
            launched(s, "reveal", &want).then_some(())
        })
    })
    .unwrap();
}

/// Covers: [F-TASK-21][FS-16-01] OpenUrl opens the link in the browser
#[test]
fn f_task_21_open_url_opens_the_link_in_the_browser() {
    run_test(&APP, &options(), "task_toast_actions", "open url", |s| {
        // 1. An upload's toast, then a press of Open URL
        begin_with(s, &["OpenUrl"])?;
        let done = complete_upload(s)?;
        click_action(s, "OpenUrl")?;
        // 2. The launcher was asked to open the link
        wait_for(Duration::from_secs(10), "the link opened", || {
            launched(s, "url", &done.url).then_some(())
        })
    })
    .unwrap();
}

/// Covers: [F-TASK-22][FS-16-01] Upload queues a new upload task for the file
#[test]
fn f_task_22_upload_queues_a_new_upload_task_for_the_file() {
    run_test(&APP, &options(), "task_toast_actions", "upload again", |s| {
        begin_with(s, &["Upload"])?;
        // 1. The first upload's toast; 2. Upload again from it
        let done = complete_upload(s)?;
        let before = tasks_of(&mut s.client)?.len();
        click_action(s, "Upload")?;
        // 3. A second task exists, and two tasks now carry the same file
        wait_for(Duration::from_secs(15), "the second task", || {
            (tasks_of(&mut s.client).ok()?.len() > before).then_some(())
        })?;
        wait_tasks_completed(s, before + 1)?;
        let want = done.file.to_string_lossy().into_owned();
        let carrying = tasks_of(&mut s.client)?
            .iter()
            .filter(|t| t["filePath"].as_str() == Some(want.as_str()))
            .count();
        assert!(carrying >= 2, "{carrying} task(s) carry {want}");
        // 4. The host got one upload per task
        let posts = s.server.received().iter().filter(|r| r.method == "POST").count();
        assert_eq!(posts, 2, "one POST per upload task");
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-TASK-23][FS-16-01] PinToScreen opens a pin window with the picture
#[test]
fn f_task_23_pin_to_screen_opens_a_pin_window_with_the_picture() {
    run_test(&APP, &options(), "task_toast_actions", "pin", |s| {
        begin_with(s, &["PinToScreen"])?;
        complete_upload(s)?;
        let known = pin_probe(&mut s.client)?["count"].as_u64().unwrap_or(0) as usize;
        click_action(s, "PinToScreen")?;
        // A new placed pin window appears
        wait_new_pin(&mut s.client, known).map(|_| ())
    })
    .unwrap();
}

/// The entry a file of this test becomes in the user's Trash: removed on drop by its exact name, and nothing else in
/// the Trash is ever touched.
#[cfg(any(target_os = "macos", target_os = "linux"))]
struct TrashEntry(std::path::PathBuf);

#[cfg(any(target_os = "macos", target_os = "linux"))]
impl TrashEntry {
    /// The place in the Trash of a file name no other run, test or user file has: `~/.Trash/<name>` on macOS, the folder of the
    /// freedesktop.org Trash specification on Linux.
    fn of(name: &str) -> Self {
        let home = std::path::PathBuf::from(std::env::var_os("HOME").expect("HOME is set"));
        // One folder per system
        let folder = if cfg!(target_os = "macos") {
            home.join(".Trash")
        } else {
            std::env::var_os("XDG_DATA_HOME")
                .map_or_else(|| home.join(".local/share"), std::path::PathBuf::from)
                .join("Trash/files")
        };
        Self(folder.join(name))
    }
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
impl Drop for TrashEntry {
    fn drop(&mut self) {
        // Only the entry of this test, by its exact unique name
        let _ = std::fs::remove_file(&self.0);
        // Linux keeps a note about each entry in the folder beside it
        if let (Some(folder), Some(name)) = (self.0.parent(), self.0.file_name()) {
            let note = format!("{}.trashinfo", name.to_string_lossy());
            let _ = std::fs::remove_file(folder.with_file_name("info").join(note));
        }
    }
}

/// Covers: [F-TASK-24][FS-16-01] DeleteFile asks first and sends the file to the Trash when confirmed
///
/// Original: `NotificationWindow` `ToastClickAction.DeleteFile` asks, then `FileHelpers.DeleteFile(path, true)`
/// (`RecycleOption.SendToRecycleBin`); `$TS` deleted for good, which is not followed. The file has a name of its own so
/// its Trash entry can be found and removed without touching anything else.
#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn f_task_24_delete_file_asks_first_and_sends_the_file_to_the_trash_when_confirmed() {
    run_test(&APP, &options(), "task_toast_actions", "delete file", |s| {
        begin_with(s, &["DeleteFile"])?;
        // 1. A completed upload of a file whose name nothing else uses (the Trash keeps names)
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_nanos();
        let name = format!("toast-trash-{}-{nanos}.png", std::process::id());
        let trash = TrashEntry::of(&name);
        let file = red_png(s, &name);
        upload_file(s, &file)?;
        wait_toast_text(s, &format!("{}/out/img", s.server.url()))?;
        click_action(s, "DeleteFile")?;
        // 2. The confirmation is a message box (the shell's `dialog` window); the file is still there while it is open
        let question = wait_for(Duration::from_secs(10), "the confirmation", || {
            let tree = s.client.inspect("dialog").ok()?;
            let ids = sx_e2e_client::screens::test_ids_in(&tree);
            ids.iter().any(|i| i == "s-com-01-yes").then_some(ids)
        })?;
        assert!(file.exists(), "the file went before the answer: {question:?}");
        assert!(!trash.0.exists(), "the Trash had the file before the answer");
        // 3. Yes sends the file to the Trash: gone from its place, in the Trash under its own name
        s.client.call(
            "ui.clickId",
            json!({ "viewport": "dialog", "id": "s-com-01-yes" }),
        )?;
        wait_for(Duration::from_secs(10), "the file moved to the Trash", || {
            (!file.exists() && trash.0.exists()).then_some(())
        })
        .map_err(|e| {
            format!(
                "{e}; at its place: {}, in the Trash: {}",
                file.exists(),
                trash.0.exists()
            )
        })
    })
    .unwrap();
}

/// Covers: [F-TASK-24][FS-16-01] answering No to the delete confirmation keeps the file
#[test]
fn f_task_24_no_keeps_the_file() {
    run_test(&APP, &options(), "task_toast_actions", "delete file no", |s| {
        begin_with(s, &["DeleteFile"])?;
        let done = complete_upload(s)?;
        click_action(s, "DeleteFile")?;
        // 1. The confirmation is open (the shell's `dialog` window)
        wait_for(Duration::from_secs(10), "the confirmation", || {
            let tree = s.client.inspect("dialog").ok()?;
            sx_e2e_client::screens::test_ids_in(&tree)
                .iter()
                .any(|i| i == "s-com-01-no")
                .then_some(())
        })?;
        // 2. No closes it
        s.client
            .call("ui.clickId", json!({ "viewport": "dialog", "id": "s-com-01-no" }))?;
        wait_for(Duration::from_secs(10), "the confirmation closed", || {
            let open = s.client.inspect("dialog").is_ok_and(|tree| {
                sx_e2e_client::screens::test_ids_in(&tree)
                    .iter()
                    .any(|i| i == "s-com-01-no")
            });
            (!open).then_some(())
        })?;
        // 3. Nothing was left to run: the toast goes (an open toast keeps the app repainting), the engine settles, and the
        //    file is still there
        trigger_job(
            &mut s.client,
            "notifications.close_active",
            json!({ "autoHide": true }),
        )?;
        wait_toast_closed(s)?;
        sx_e2e_client::harness::when_idle(&mut s.client)?;
        assert!(done.file.exists(), "No deleted the file {:?}", done.file);
        Ok(())
    })
    .unwrap();
}

/// Covers: [FS-16-02][F-TASK-12] a second toast replaces the first and its buttons show on hover
#[test]
fn fs_16_02_a_second_toast_replaces_the_first_and_its_buttons_show_on_hover() {
    run_test(&APP, &options(), "task_toast_actions", "replace", |s| {
        begin(s)?;
        // 1. Two uploads in a row, the second with its own link
        let base = s.server.url();
        // The host answers each upload with the next link (an exact route answers one body, so it is set before each upload)
        let answer = |s: &mut sx_e2e_client::session::Session, n: u32| {
            s.server.reply(
                IMG_ROUTE,
                MockReply {
                    body: json!({ "link": format!("{base}/n/{n}") })
                        .to_string()
                        .into_bytes(),
                    ..MockReply::default()
                },
            );
        };
        answer(s, 1);
        let first = red_png(s, &unique("toast", "png"));
        upload_file(s, &first)?;
        wait_toast_text(s, &format!("{base}/n/1"))?;
        answer(s, 2);
        let second = red_png(s, &unique("toast", "png"));
        upload_file(s, &second)?;
        // 2. The newest link replaces the first on the one toast window
        let texts = wait_toast_text(s, &format!("{base}/n/2"))?;
        assert!(!texts.iter().any(|t| t == &format!("{base}/n/1")), "{texts:?}");
        // 3. Hovering shows one button per applicable action
        hover_toast(s)?;
        assert_eq!(
            toast_buttons(s).len(),
            ALL_ACTIONS.len(),
            "{:?}",
            toast_buttons(s)
        );
        Ok(())
    })
    .unwrap();
}

/// Covers: [FS-16-03][F-TASK-12] a text-only tip offers no file buttons
#[test]
fn fs_16_03_a_text_only_tip_offers_only_close() {
    run_test(&APP, &options(), "task_toast_actions", "tip buttons", |s| {
        begin(s)?;
        // 1. A tip has neither file nor link
        raise_tip(s, "Custom window not found")?;
        wait_toast_text(s, "Custom window not found")?;
        hover_toast(s)?;
        // 2. Only Close applies
        assert_eq!(toast_buttons(s), vec![button_id("CloseNotification")]);
        Ok(())
    })
    .unwrap();
}

/// Covers: [FS-16-03][F-TASK-12] a non-image file offers no image actions
#[test]
fn fs_16_03_a_non_image_file_offers_no_image_actions() {
    run_test(&APP, &options(), "task_toast_actions", "file buttons", |s| {
        begin(s)?;
        // 1. A text file goes to the file host
        let file = input_file(s, "note.txt", b"words");
        let link = format!("{}/out/file", s.server.url());
        s.server.reply(
            FILE_ROUTE,
            MockReply {
                body: json!({ "link": link }).to_string().into_bytes(),
                ..MockReply::default()
            },
        );
        upload_file(s, &file)?;
        wait_toast_text(s, &link)?;
        hover_toast(s)?;
        // 2. It has a file and a link but no picture: Annotate, Copy image and Pin are hidden, the rest show
        let shown = toast_buttons(s);
        // Each of the three is hidden
        for hidden in ["AnnotateImage", "CopyImageToClipboard", "PinToScreen"] {
            assert!(
                !shown.contains(&button_id(hidden)),
                "{hidden} is shown: {shown:?}"
            );
        }
        assert!(shown.contains(&button_id("OpenFile")), "{shown:?}");
        assert_eq!(shown.len(), ALL_ACTIONS.len() - 3, "{shown:?}");
        Ok(())
    })
    .unwrap();
}

/// Covers: [FS-16-03][F-TASK-12] the four default buttons are all inside the toast window, so each one can be pressed
#[test]
fn fs_16_04_the_default_buttons_fit_inside_the_toast_window() {
    run_test(&APP, &options(), "task_toast_actions", "buttons fit", |s| {
        // 1. The default button list (`NotificationActionButton` defaults of the settings schema)
        begin_with(
            s,
            &["CopyImageToClipboard", "AnnotateImage", "PinToScreen", "Upload"],
        )?;
        complete_upload(s)?;
        hover_toast(s)?;
        // 2. The window is the unnamed root node of the toast tree: the `Unknown` node that starts at the origin
        let tree = toast_tree(s).ok_or("no toast")?;
        let window_right = tree["nodes"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|n| n["role"] == "Unknown" && n["bounds"][0] == 0.0 && n["bounds"][1] == 0.0)
            .find_map(|n| n["bounds"][2].as_f64())
            .ok_or("the toast tree has no root node with bounds")?;
        // 3. Each button ends before the window does; one that ends after it is clipped and a click on it hits nothing
        for id in toast_buttons(s) {
            let node =
                sx_e2e_client::main_window::node_in(&tree, &id).ok_or("a drawn button is not in the tree")?;
            let right = node["bounds"][2].as_f64().ok_or("the button has no bounds")?;
            assert!(
                right <= window_right,
                "{id} ends at {right}, the window at {window_right}"
            );
        }
        Ok(())
    })
    .unwrap();
}

/// Covers: [FS-16-01] ToastWindowAutoHide closes the toast when a new capture starts
#[test]
fn fs_16_01_toast_window_auto_hide_closes_the_toast_when_a_new_capture_starts() {
    run_test(&APP, &options(), "task_toast_actions", "auto hide", |s| {
        begin(s)?;
        // 1. A toast on screen, auto-hide on
        complete_upload(s)?;
        // The toast is still open before the capture (a toast that ended by itself would pass the check below for the wrong reason)
        assert!(toast_tree(s).is_some(), "no toast before the capture");
        set(
            s,
            &[(
                "DefaultTaskSettings.GeneralSettings.ToastWindowAutoHide",
                json!(true),
            )],
        )?;
        // 2. A capture closes it (the capture's own completion toast comes later or not at all)
        set(
            s,
            &[
                (
                    "DefaultTaskSettings.GeneralSettings.ShowToastNotificationAfterTaskCompleted",
                    json!(false),
                ),
                ("DefaultTaskSettings.AfterCaptureJob", json!("SaveImageToFile")),
            ],
        )?;
        trigger_job(&mut s.client, "jobs.run", json!({ "job": "PrintScreen" }))?;
        wait_toast_closed(s)?;
        // 3. The toast stayed closed: nothing showed it again
        assert!(toast_tree(s).is_none());
        Ok(())
    })
    .unwrap();
}
