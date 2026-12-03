//! Port of `$TS` `task-actions.test.ts` (flow 16 §2, S-SHELL-01; F-TASK-25, F-TASK-26, FS-16-04, FS-16-05): one task with
//! a file, a thumbnail file, a link, a short link, a thumbnail link and a deletion link goes through the real context
//! menu, the default open/copy keys and the thumbnail click action. The effects are read from the shell log, the
//! clipboard and the windows the app opens.
//!
//! One `$TS` step is not ported: "ThumbnailClickAction Default opens the viewer on a click" (the last step of the
//! click-action case). The Rust main window keeps the original's rule (Default: a click only selects, a double click opens;
//! pinned by `main_window.rs`), which the `$TS` deviation of flow 16 §2 contradicts: see `E2E-REPORT.md`.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::editor::wait_probe;
use sx_e2e_client::harness::{trigger_job, wait_for};
use sx_e2e_client::main_window::{click_node, node_in, selected_ids, tasks_of, tile_ids, wait_node};
use sx_e2e_client::mock_http::MockReply;
use sx_e2e_client::pipeline::{configure_pipeline, read_clipboard, shell_log};
use sx_e2e_client::session::{FileSession, Session, SessionOptions, run_test};

#[path = "task_support.rs"]
mod task_support;
use task_support::{IMG_ROUTE, SHORTEN_ROUTE, set};

static APP: FileSession = OnceLock::new();

/// The app launch of this file.
fn options() -> SessionOptions {
    task_support::options(env!("CARGO_BIN_EXE_sharex-desktop"))
}

/// `set`, then a frame, so the main window has read the new value before the next click on a tile.
fn set_settled(s: &mut Session, edits: &[(&str, Value)]) -> Result<(), String> {
    set(s, edits)?;
    s.client.settle(Duration::from_secs(5))
}

/// The key that works as the platform's command key (Cmd on macOS, Ctrl elsewhere).
const MOD: &str = if cfg!(target_os = "macos") {
    "mac_cmd"
} else {
    "ctrl"
};

/// The links the mock host hands out; the main one ends in `.png` so it counts as a picture link.
struct Links {
    url: String,
    short: String,
    thumb: String,
    del: String,
}

/// The links of this session's mock host.
fn links(s: &Session) -> Links {
    let base = s.server.url();
    Links {
        url: format!("{base}/o/pic.png"),
        short: format!("{base}/s/1"),
        thumb: format!("{base}/o/thumb.png"),
        del: format!("{base}/o/del"),
    }
}

/// Every case starts from an empty grid, an image host that answers the links, a shortener, and "save, thumbnail, upload,
/// shorten" as the after-capture work (`$TS` `beforeEach`).
fn begin_actions(s: &mut Session) -> Result<(), String> {
    // 1. The earlier case's tiles and dialogs are gone, and so is a menu it left open (Escape closes the popups)
    sx_e2e_client::pipeline::close_pipeline_windows(&mut s.client)?;
    s.client.call("ui.key", json!({ "key": "Escape" }))?;
    // 2. The hosts answer: the image host with the link, the thumbnail link and the deletion link, the shortener with the short link
    let l = links(s);
    s.server.reply(
        IMG_ROUTE,
        MockReply {
            body: json!({ "link": l.url, "thumb": l.thumb, "del": l.del })
                .to_string()
                .into_bytes(),
            ..MockReply::default()
        },
    );
    s.server.reply(
        SHORTEN_ROUTE,
        MockReply {
            body: json!({ "short": l.short }).to_string().into_bytes(),
            ..MockReply::default()
        },
    );
    // 3. Uploads on and unasked, the grid in capture order, a click only selects, and no toast gets in the way
    set(
        s,
        &[
            ("DisableUpload", json!(false)),
            ("ShowLargeFileSizeWarning", json!(0)),
            ("ShowMultiUploadWarning", json!(false)),
            ("ShowMostRecentTaskFirst", json!(false)),
            ("ThumbnailClickAction", json!("Default")),
            (
                "DefaultTaskSettings.GeneralSettings.ShowToastNotificationAfterTaskCompleted",
                json!(false),
            ),
        ],
    )?;
    // 4. The pipeline's thumbnail size and the shortener of the after-upload work. The capture job is not driven by
    //    `jobs.run PrintScreen` here: the jobs feature runs with the schema's default task settings, not the document's
    //    (see `E2E-REPORT.md`), so the job names its flags itself, as `uploads.rs` does.
    configure_pipeline(
        &mut s.client,
        &s.personal_folder,
        &json!({ "thumbnailWidth": 32, "thumbnailHeight": 0, "thumbnailCheckSize": false }),
    )?;
    trigger_job(
        &mut s.client,
        "tasks.configure_upload",
        json!({
            "imageDestination": "CustomImageUploader",
            "afterUpload": AFTER_UPLOAD_USE_URL_SHORTENER,
            "shortenerDestination": "CustomURLShortener",
        }),
    )
    .map(|_| ())
}

/// `AfterUploadTasks::USE_URL_SHORTENER`, the bit `configure_upload` takes.
const AFTER_UPLOAD_USE_URL_SHORTENER: u32 = 1 << 1;

/// The after-capture work of the cases: save, thumbnail file, upload.
const AFTER_CAPTURE: &str = "SaveImageToFile, SaveThumbnailImageToFile, UploadImageToHost";

/// Runs one capture and upload and returns the id of the new task once it is completed and its tile has its picture
/// (`$TS` `finishedTask`).
fn finished_task(s: &mut Session) -> Result<String, String> {
    // 1. Capture with the after-capture work and wait for the upload and the shortening
    let known: Vec<Value> = tasks_of(&mut s.client)?.iter().map(|t| t["id"].clone()).collect();
    let settings = json!({ "UseDefaultAfterCaptureJob": false, "AfterCaptureJob": AFTER_CAPTURE });
    trigger_job(
        &mut s.client,
        "capture.fullscreen",
        json!({ "settings": settings }),
    )?;
    // 2. The new task is complete
    let task = wait_for(Duration::from_secs(30), "a completed task", || {
        let list = tasks_of(&mut s.client).ok()?;
        list.into_iter()
            .find(|t| !known.contains(&t["id"]) && t["phase"] == "completed")
    })?;
    let id = task["id"].as_u64().ok_or("the task has no id")?.to_string();
    // 3. Its tile has its picture
    wait_node(&mut s.client, &format!("s-main-tile-image-{id}"))?;
    Ok(id)
}

/// The node id of the tile of task `id`.
fn tile(id: &str) -> String {
    format!("s-main-tile-{id}")
}

/// The margin between the grid area and the window's edge, in points.
const PANEL_MARGIN: f64 = 8.0;

/// The ids of the menu entries the main window draws now.
fn menu_ids(s: &mut Session) -> Vec<String> {
    s.client
        .inspect("main")
        .map(|tree| {
            sx_e2e_client::screens::test_ids_in(&tree)
                .into_iter()
                .filter(|id| id.starts_with("s-main-menu-"))
                .collect()
        })
        .unwrap_or_default()
}

/// Waits for a menu entry; a timeout names the entries that are drawn instead.
fn wait_entry(s: &mut Session, entry: &str) -> Result<(), String> {
    wait_node(&mut s.client, &format!("s-main-menu-{entry}"))
        .map(|_| ())
        .map_err(|e| format!("{e}; the menu draws {:?}", menu_ids(s)))
}

/// Opens the context menu of a tile and picks `parent > entry` (`$TS` `choose`).
fn choose(s: &mut Session, id: &str, parent: &str, entry: &str) -> Result<(), String> {
    // 1. The menu of the tile, then its submenu
    click_node(&mut s.client, &tile(id), "right", &[])?;
    wait_entry(s, parent)?;
    click_node(&mut s.client, &format!("s-main-menu-{parent}"), "left", &[])?;
    // 2. The entry inside the submenu
    wait_entry(s, entry)?;
    // 3. A click on an entry the window does not show lands on nothing, so the submenu scrolls until the entry ends inside
    //    the window: the grid area (`s-main-background`) ends one panel margin above the window's bottom edge
    scroll_entry_into_view(s, entry)?;
    click_node(&mut s.client, &format!("s-main-menu-{entry}"), "left", &[])
}

/// The bottom edge of the node `id` in the main window's tree, and the bottom edge of the window itself.
fn bottoms(s: &mut Session, id: &str) -> Result<(f64, f64), String> {
    let tree = s.client.inspect("main")?;
    let window_bottom = node_in(&tree, "s-main-background")
        .and_then(|n| n["bounds"][3].as_f64())
        .ok_or("the main window has no grid area with bounds")?
        + PANEL_MARGIN;
    let bottom = node_in(&tree, id)
        .and_then(|n| n["bounds"][3].as_f64())
        .ok_or_else(|| format!("`{id}` has no bounds"))?;
    Ok((bottom, window_bottom))
}

/// Turns the wheel over the open submenu until `entry` ends inside the window (a submenu with more rows than the window
/// has room for scrolls instead of running past its bottom edge).
fn scroll_entry_into_view(s: &mut Session, entry: &str) -> Result<(), String> {
    let id = format!("s-main-menu-{entry}");
    // Each turn of the wheel moves the entry up; the loop is bounded by the menu's length
    for _ in 0..30 {
        let (bottom, window_bottom) = bottoms(s, &id)?;
        // Inside the window: done
        if bottom <= window_bottom {
            return Ok(());
        }
        // Any other row of the same column that is in view anchors the pointer over the submenu
        let tree = s.client.inspect("main")?;
        let target = node_in(&tree, &id).ok_or("the entry is not drawn")?;
        let (left, right) = (
            target["bounds"][0].as_f64().unwrap_or(0.0),
            target["bounds"][2].as_f64().unwrap_or(0.0),
        );
        let anchor = tree["nodes"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|n| n["id"].as_str().is_some_and(|i| i.starts_with("s-main-menu-")))
            .find(|n| {
                n["bounds"][0].as_f64() == Some(left)
                    && n["bounds"][2].as_f64() == Some(right)
                    && n["bounds"][3].as_f64().is_some_and(|b| b <= window_bottom - 40.0)
                    && n["bounds"][1].as_f64().is_some_and(|t| t >= 40.0)
            })
            .ok_or_else(|| format!("`{entry}` ends at y={bottom}, below the window at y={window_bottom}, and no row of its submenu is in view to scroll"))?;
        let (x, y) = (
            (left + right) / 2.0,
            (anchor["bounds"][1].as_f64().unwrap_or(0.0) + anchor["bounds"][3].as_f64().unwrap_or(0.0)) / 2.0,
        );
        // A turn that moves the submenu up is a negative wheel delta
        s.client.call(
            "ui.wheel",
            json!({ "x": x, "y": y, "dy": -150.0, "viewport": "main" }),
        )?;
        // The entry moved (or the menu cannot scroll any further, which the next turn reports)
        let moved = wait_for(Duration::from_secs(5), "the submenu to scroll", || {
            let (now, _) = bottoms(s, &id).ok()?;
            ((now - bottom).abs() > 1.0).then_some(())
        });
        // A menu that did not move at all has nothing more to scroll to
        if moved.is_err() {
            let (now, window_bottom) = bottoms(s, &id)?;
            return Err(format!(
                "`{entry}` ends at y={now}, below the window's bottom edge at y={window_bottom}, and the submenu did not scroll"
            ));
        }
    }
    Err(format!("`{entry}` never came into view"))
}

/// The text on the clipboard now.
fn clipboard_text(s: &mut Session) -> String {
    read_clipboard(&mut s.client)
        .ok()
        .and_then(|c| c.text)
        .unwrap_or_default()
}

/// Waits until the clipboard holds `want`.
fn wait_clipboard(s: &mut Session, label: &str, want: &str) -> Result<(), String> {
    let mut last = String::new();
    wait_for(Duration::from_secs(10), label, || {
        last = clipboard_text(s);
        (last == want).then_some(())
    })
    .map_err(|e| format!("{e}: wanted {want:?}, the clipboard held {last:?}"))
}

/// Waits until the shell log holds a call of `kind` whose target satisfies `matches`.
fn wait_shell(
    s: &mut Session,
    label: &str,
    kind: &str,
    matches: impl Fn(&str) -> bool,
) -> Result<(), String> {
    let mut seen = Vec::new();
    // A timeout names what the shell log held instead
    wait_for(Duration::from_secs(10), label, || {
        let calls = shell_log(&mut s.client).ok()?;
        seen = calls.iter().map(|c| format!("{}:{}", c.kind, c.target)).collect();
        calls
            .iter()
            .any(|c| c.kind == kind && matches(&c.target))
            .then_some(())
    })
    .map_err(|e| format!("{e}: the shell log held {seen:?}"))
}

/// The file path of the only task.
fn only_file(s: &mut Session) -> Result<String, String> {
    let tasks = tasks_of(&mut s.client)?;
    tasks[0]["filePath"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| format!("no file path in {tasks:?}"))
}

/// Covers: [F-TASK-25] Open > each URL variant, the file, its folder and the thumbnail file
#[test]
fn f_task_25_open_each_url_variant_the_file_its_folder_and_the_thumbnail_file() {
    run_test(&APP, &options(), "task_actions", "open entries", |s| {
        begin_actions(s)?;
        let id = finished_task(s)?;
        let l = links(s);
        let file = only_file(s)?;
        // 1. The four links open in the browser
        for (entry, url) in [
            ("open-url", &l.url),
            ("open-shortened-url", &l.short),
            ("open-thumbnail-url", &l.thumb),
            ("open-deletion-url", &l.del),
        ] {
            choose(s, &id, "open", entry)?;
            wait_shell(s, entry, "url", |t| t == url)?;
        }
        // 2. The file opens, its folder is revealed, and the thumbnail file opens
        choose(s, &id, "open", "open-file")?;
        wait_shell(s, "file opened", "path", |t| t == file)?;
        choose(s, &id, "open", "open-folder")?;
        wait_shell(s, "folder revealed", "reveal", |t| t == file)?;
        choose(s, &id, "open", "open-thumbnail-file")?;
        wait_shell(s, "thumbnail file opened", "path", |t| t.contains("-thumbnail"))
    })
    .unwrap();
}

/// Covers: [F-TASK-25] Enter opens the shortened link first (default open)
#[test]
fn f_task_25_enter_opens_the_shortened_link_first() {
    run_test(&APP, &options(), "task_actions", "enter", |s| {
        begin_actions(s)?;
        let id = finished_task(s)?;
        // 1. Select the tile and press Enter
        click_node(&mut s.client, &tile(&id), "left", &[])?;
        s.client.call("ui.key", json!({ "key": "Enter" }))?;
        // 2. The short link wins over the link and the file
        let short = links(s).short;
        wait_shell(s, "short link opened", "url", |t| t == short)
    })
    .unwrap();
}

/// Covers: [F-TASK-26] Copy > the URLs, the file names and the dimensions
#[test]
fn f_task_26_copy_the_urls_the_file_names_and_the_dimensions() {
    run_test(&APP, &options(), "task_actions", "copy entries", |s| {
        begin_actions(s)?;
        let id = finished_task(s)?;
        let l = links(s);
        let file = only_file(s)?;
        let base = file.rsplit('/').next().unwrap().to_owned();
        let stem = base
            .rsplit_once('.')
            .map_or(base.clone(), |(stem, _)| stem.to_owned());
        // 1. Each entry puts its text on the clipboard
        let expected = [
            ("copy-url", l.url.clone()),
            ("copy-shortened-url", l.short.clone()),
            ("copy-thumbnail-url", l.thumb.clone()),
            ("copy-deletion-url", l.del.clone()),
            ("copy-file-path", file.clone()),
            ("copy-file-name-ext", base),
            ("copy-file-name", stem),
        ];
        // Each copy entry must put its expected text on the clipboard
        for (entry, text) in expected {
            choose(s, &id, "copy", entry)?;
            wait_clipboard(s, entry, &text)?;
        }
        // 2. The dimensions are "width x height" of the picture
        choose(s, &id, "copy", "copy-image-dimensions")?;
        let mut last = String::new();
        wait_for(Duration::from_secs(10), "dimensions", || {
            last = clipboard_text(s);
            let (w, h) = last.split_once(" x ")?;
            (w.parse::<u32>().is_ok() && h.parse::<u32>().is_ok()).then_some(())
        })
        .map_err(|e| format!("{e}: the clipboard held {last:?}"))
    })
    .unwrap();
}

/// Covers: [F-TASK-26] Copy > Folder puts the folder of the file on the clipboard (the last entry of the Copy submenu)
#[test]
fn f_task_26_copy_folder_puts_the_folder_of_the_file_on_the_clipboard() {
    run_test(&APP, &options(), "task_actions", "copy folder", |s| {
        begin_actions(s)?;
        let id = finished_task(s)?;
        let file = only_file(s)?;
        let folder = file.rsplit_once('/').unwrap().0.to_owned();
        // The folder is the file's directory
        choose(s, &id, "copy", "copy-folder")?;
        wait_clipboard(s, "folder copied", &folder)
    })
    .unwrap();
}

/// Covers: [F-TASK-26] Copy > HTML, forum and Markdown forms of the link, the image and the linked image
#[test]
fn f_task_26_copy_html_forum_and_markdown_forms_of_the_link_the_image_and_the_linked_image() {
    run_test(&APP, &options(), "task_actions", "copy forms", |s| {
        begin_actions(s)?;
        let id = finished_task(s)?;
        let l = links(s);
        // Each form wraps the link (and the thumbnail link) in its own markup
        let forms = [
            ("copy-html-link", format!(r#"<a href="{0}">{0}</a>"#, l.url)),
            ("copy-html-image", format!(r#"<img src="{}">"#, l.url)),
            (
                "copy-html-linked-image",
                format!(r#"<a href="{}"><img src="{}"></a>"#, l.url, l.thumb),
            ),
            ("copy-forum-link", format!("[url]{}[/url]", l.url)),
            ("copy-forum-image", format!("[img]{}[/img]", l.url)),
            (
                "copy-forum-linked-image",
                format!("[url={}][img]{}[/img][/url]", l.url, l.thumb),
            ),
            ("copy-markdown-link", format!("[{0}]({0})", l.url)),
            ("copy-markdown-image", format!("![]({})", l.url)),
            (
                "copy-markdown-linked-image",
                format!("[![]({})]({})", l.thumb, l.url),
            ),
        ];
        // Each form is copied through its menu entry and compared
        for (entry, text) in forms {
            choose(s, &id, "copy", entry)?;
            wait_clipboard(s, entry, &text)?;
        }
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-TASK-26] the copy shortcut copies the shortened link (default copy)
#[test]
fn f_task_26_the_copy_shortcut_copies_the_shortened_link() {
    run_test(&APP, &options(), "task_actions", "copy key", |s| {
        begin_actions(s)?;
        let id = finished_task(s)?;
        // 1. Select the tile and press the copy shortcut
        click_node(&mut s.client, &tile(&id), "left", &[])?;
        s.client
            .call("ui.key", json!({ "key": "C", "modifiers": [MOD] }))?;
        // 2. The short link wins over the link and the path
        let short = links(s).short;
        wait_clipboard(s, "short link copied", &short)
    })
    .unwrap();
}

/// Covers: [FS-16-05] copying with several tasks selected joins one line per task
#[test]
fn fs_16_05_copying_with_several_tasks_selected_joins_one_line_per_task() {
    run_test(&APP, &options(), "task_actions", "copy several", |s| {
        begin_actions(s)?;
        // 1. Two finished tasks, both selected
        let first = finished_task(s)?;
        let second = finished_task(s)?;
        click_node(&mut s.client, &tile(&first), "left", &[])?;
        click_node(&mut s.client, &tile(&second), "left", &[MOD])?;
        // 2. Copy > File path joins both paths, one per line
        click_node(&mut s.client, &tile(&first), "right", &[])?;
        wait_entry(s, "copy")?;
        click_node(&mut s.client, "s-main-menu-copy", "left", &[])?;
        wait_entry(s, "copy-file-path")?;
        click_node(&mut s.client, "s-main-menu-copy-file-path", "left", &[])?;
        let paths: Vec<String> = tasks_of(&mut s.client)?
            .iter()
            .filter_map(|t| t["filePath"].as_str().map(str::to_owned))
            .collect();
        assert_eq!(paths.len(), 2, "{paths:?}");
        // Matches LF or CRLF line endings of the joined clipboard text
        let mut last = String::new();
        wait_for(Duration::from_secs(10), "both paths copied", || {
            last = clipboard_text(s);
            let lines: Vec<&str> = last.lines().collect();
            paths.iter().all(|p| lines.contains(&p.as_str())).then_some(())
        })
        .map_err(|e| format!("{e}: the clipboard held {last:?}"))
    })
    .unwrap();
}

/// Covers: [FS-16-04] each ThumbnailClickAction acts on a click of the tile (OpenURL, OpenFile, OpenFolder, EditImage)
#[test]
fn fs_16_04_each_thumbnail_click_action_acts_on_a_click_of_the_tile() {
    run_test(&APP, &options(), "task_actions", "click actions", |s| {
        begin_actions(s)?;
        let id = finished_task(s)?;
        let file = only_file(s)?;
        let short = links(s).short;
        // 1. OpenURL opens the short link
        set_settled(s, &[("ThumbnailClickAction", json!("OpenURL"))])?;
        click_node(&mut s.client, &tile(&id), "left", &[])?;
        wait_shell(s, "OpenURL", "url", |t| t == short)?;
        // 2. OpenFile opens the file
        set_settled(s, &[("ThumbnailClickAction", json!("OpenFile"))])?;
        click_node(&mut s.client, &tile(&id), "left", &[])?;
        wait_shell(s, "OpenFile", "path", |t| t == file)?;
        // 3. OpenFolder reveals it
        set_settled(s, &[("ThumbnailClickAction", json!("OpenFolder"))])?;
        click_node(&mut s.client, &tile(&id), "left", &[])?;
        wait_shell(s, "OpenFolder", "reveal", |t| t == file)?;
        // 4. EditImage opens the editor on the file's picture
        set_settled(s, &[("ThumbnailClickAction", json!("EditImage"))])?;
        // The editor window keeps the app repainting, so this click is not followed by a settle
        let (x, y) = sx_e2e_client::main_window::center_of(&s.client.inspect("main")?, &tile(&id))?;
        s.client.call(
            "ui.click",
            json!({ "x": x, "y": y, "button": "left", "modifiers": [] }),
        )?;
        wait_probe(&mut s.client, "the editor with the picture", |p| {
            p["hasPicture"] == true
        })
        .map(|_| ())
    })
    .unwrap();
}

/// Covers: [FS-16-04] Select only selects: no window and no shell call
#[test]
fn fs_16_04_select_only_selects_no_window_and_no_shell_call() {
    run_test(&APP, &options(), "task_actions", "select only", |s| {
        begin_actions(s)?;
        let id = finished_task(s)?;
        // 1. Select must only change the selection, never open or launch anything
        set(s, &[("ThumbnailClickAction", json!("Select"))])?;
        let shells = shell_log(&mut s.client)?.len();
        // An editor of an earlier case may still be open, so the editor is compared before and after the click
        let editor_before = sx_e2e_client::editor::probe(&mut s.client)?;
        click_node(&mut s.client, &tile(&id), "left", &[])?;
        // 2. The tile is selected, nothing was launched, and the editor is as it was
        let tree = s.client.inspect("main")?;
        assert_eq!(selected_ids(&tree), vec![id.clone()]);
        assert_eq!(shell_log(&mut s.client)?.len(), shells);
        assert_eq!(
            sx_e2e_client::editor::probe(&mut s.client)?,
            editor_before,
            "the editor changed"
        );
        Ok(())
    })
    .unwrap();
}

/// Covers: [FS-16-04] ShowMostRecentTaskFirst puts the newest tile first
#[test]
fn fs_16_04_show_most_recent_task_first_puts_the_newest_tile_first() {
    run_test(&APP, &options(), "task_actions", "newest first", |s| {
        begin_actions(s)?;
        // 1. Oldest first by default
        let first = finished_task(s)?;
        let second = finished_task(s)?;
        let main = s.client.inspect("main")?;
        assert_eq!(tile_ids(&main), vec![first.clone(), second.clone()]);
        assert!(node_in(&main, &tile(&first)).is_some());
        // 2. Newest first when the setting is on
        set(s, &[("ShowMostRecentTaskFirst", json!(true))])?;
        wait_for(Duration::from_secs(10), "newest first", || {
            let tree = s.client.inspect("main").ok()?;
            (tile_ids(&tree) == vec![second.clone(), first.clone()]).then_some(())
        })
    })
    .unwrap();
}
