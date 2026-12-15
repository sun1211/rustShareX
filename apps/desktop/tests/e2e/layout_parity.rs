//! Capture tool of the layout audit (plan v3 Stage F, `docs/plan/v3/07-layout-audit.md`): opens each Rust screen that has an
//! Electron baseline in `$TS` (`apps/desktop/e2e/visual/mac/<id>.<theme>.png`), in the same state and both themes, and writes
//! `target/parity/rust/<id>.<theme>.png` plus a sidecar `<id>.<theme>.json`. `cargo xtask parity` measures them against the
//! Electron pictures.
//!
//! This is a capture tool, not a test of the layout: a case fails only when its screen could not be opened or
//! photographed, never because of how the screen looks. It never writes into a baseline folder. The state each case opens
//! is the one the `$TS` visual specs (`visual-*.test.ts`) open; where the Rust app cannot reach it the same way, the
//! inventory (`07-layout-audit.md`) says so in its "How Rust opens it" column.
//!
//! Run all: `cargo xtask e2e --suite layout_parity` (about 6 minutes); one state: `cargo test --profile e2e -p sharex-desktop
//! --features e2e --test layout_parity -- s_set_01`.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::path::PathBuf;
use std::time::Duration;
use sx_e2e_client::editor::{blank, drag_image, resize, select_tool};
use sx_e2e_client::harness::{trigger_job, wait_for, when_idle};
use sx_e2e_client::parity::{Shot, capture, rust_dir};
use sx_e2e_client::pipeline::wait_for_dialog;
use sx_e2e_client::screens::Theme;
use sx_e2e_client::session::{Session, SessionOptions};
use sx_e2e_client::upload_suites::trigger_hotkey_job;

/// The settings window helpers the settings suites share (`open_window`, `goto_page`).
#[path = "settings_sweep.rs"]
mod settings_sweep;

/// The seeder and the drivers of the two history windows (`$TS` `support/history-fixture.ts`).
#[path = "history_support.rs"]
mod history_support;

/// How the app is started for a state.
#[derive(Clone, Copy)]
enum Launch {
    /// The app as it starts: no fake screen, no mock host.
    Plain,
    /// The one-display fake screen (captures return a fixed picture) and provider hosts answering from the mock host.
    Mock,
    /// The fake screen of two displays, the second at a negative origin, with one fake desktop window (the region overlay).
    Overlay,
}

/// The fake desktop window of the overlay state, in physical virtual-screen pixels (`$TS` `visual-capture.test.ts`).
const FAKE_WINDOWS: &str = r#"{"windows":[
  {"id":"101","title":"Notes - Editor","processName":"notes","bounds":{"x":20,"y":30,"width":200,"height":120}}],
  "active":"101"}"#;

/// The launch options of a state.
fn options(launch: Launch) -> SessionOptions {
    let app = env!("CARGO_BIN_EXE_sharex-desktop");
    // The fixture folder of a fake display layout
    let layout = |name: &str| {
        sx_e2e_client::editor::layout(name)
            .canonicalize()
            .expect("the display fixture exists")
            .to_string_lossy()
            .into_owned()
    };
    // One launch per kind of state
    match launch {
        Launch::Plain => SessionOptions {
            app: app.into(),
            ..SessionOptions::default()
        },
        // The same launch the upload suites use, so the pipeline states match their E2E suites
        Launch::Mock => sx_e2e_client::upload_suites::options(app, true).expect("the options"),
        Launch::Overlay => SessionOptions {
            app: app.into(),
            env: vec![
                ("SHAREX_E2E_FAKE_CAPTURE".to_owned(), layout("negative-origin")),
                ("SHAREX_E2E_FAKE_WINDOWS".to_owned(), FAKE_WINDOWS.to_owned()),
            ],
            ..SessionOptions::default()
        },
    }
}

/// Opens one state on its own app launch and captures it in both themes; the case fails only when the screen did not open
/// or could not be photographed.
fn run_state(id: &str, launch: Launch, open: impl FnOnce(&mut Session) -> Result<Shot, String>) {
    let mut s =
        Session::start(&options(launch)).unwrap_or_else(|e| panic!("{id}: the app did not start: {e}"));
    let dir = rust_dir(&PathBuf::from(env!("CARGO_MANIFEST_DIR")));
    let outcome = (|| -> Result<(), String> {
        when_idle(&mut s.client)?;
        let shot = open(&mut s)?;
        // Both themes of the one open window, as `$TS` `expectBaselines` does
        for theme in [Theme::Dark, Theme::Light] {
            capture(&mut s.client, &dir, id, theme, &shot)?;
        }
        Ok(())
    })();
    s.close();
    // A screen that did not open fails its case with the reason
    if let Err(message) = outcome {
        panic!("{id}: the screen did not open or could not be photographed: {message}");
    }
}

/// Waits until the window `viewport` has drawn: its tree has elements with bounds. Then lets it settle.
fn wait_drawn(s: &mut Session, viewport: &str) -> Result<(), String> {
    wait_for(Duration::from_secs(20), &format!("the {viewport} window"), || {
        let tree = s.client.inspect(viewport).ok()?;
        // Drawn: at least one element has a rectangle (the smallest windows have only a handful of elements)
        let placed = tree["nodes"]
            .as_array()?
            .iter()
            .filter(|n| n["bounds"].is_array())
            .count();
        (placed >= 1).then_some(())
    })?;
    // A window that keeps repainting (the actions strip) never settles: the picture is taken anyway
    let _ = s.client.settle(Duration::from_secs(5));
    // The window lays out over a few frames
    std::thread::sleep(Duration::from_millis(500));
    Ok(())
}

/// The window of a job (`$TS` `triggerJob` + `windowPage`).
fn open_job(s: &mut Session, job: &str, viewport: &str) -> Result<Shot, String> {
    trigger_job(&mut s.client, "jobs.run", json!({ "job": job }))?;
    wait_drawn(s, viewport)?;
    Ok(Shot::window(viewport))
}

/// The main window as it starts: the empty hotkey state.
fn open_main(s: &mut Session) -> Result<Shot, String> {
    wait_drawn(s, "main")?;
    Ok(Shot::window("main"))
}

/// The custom uploader window (`$TS` `nav-custom-uploaders`), with the empty library.
fn open_custom_uploaders(s: &mut Session) -> Result<Shot, String> {
    sx_e2e_client::custom_uploaders::open_window(&mut s.client)?;
    wait_drawn(s, sx_e2e_client::custom_uploaders::VIEWPORT)?;
    Ok(Shot::window(sx_e2e_client::custom_uploaders::VIEWPORT))
}

/// The About window, opened from the main window's rail (`$TS` `visual-shell.test.ts`).
fn open_about(s: &mut Session) -> Result<Shot, String> {
    wait_drawn(s, "main")?;
    s.client.click_id("s-main-nav-about")?;
    wait_drawn(s, "about")?;
    Ok(Shot::window("about"))
}

/// A page of the application settings window (`$TS` `openWindow("application-settings", …, page)`).
fn open_application_page(s: &mut Session, page: &str) -> Result<Shot, String> {
    settings_sweep::open_window(s, &settings_sweep::APPLICATION)?;
    // General is the page the window opens on
    if page != "general" {
        settings_sweep::goto_page(s, &settings_sweep::APPLICATION, page)?;
    }
    wait_drawn(s, "settings")?;
    Ok(Shot::window("settings"))
}

/// A page of the default task settings window.
fn open_task_page(s: &mut Session, page: &str) -> Result<Shot, String> {
    settings_sweep::open_window(s, &settings_sweep::TASK)?;
    // The page is reached by its navigation row, `t-<page>`
    settings_sweep::goto_page(s, &settings_sweep::TASK, &format!("t-{page}"))?;
    wait_drawn(s, "task-settings")?;
    Ok(Shot::window("task-settings"))
}

/// The destination settings window on one page (`$TS` `nav-imgur`).
fn open_destination_page(s: &mut Session, page: &str) -> Result<Shot, String> {
    sx_e2e_client::destinations::open_page(&mut s.client, page)?;
    wait_drawn(s, sx_e2e_client::destinations::VIEWPORT)?;
    Ok(Shot::window(sx_e2e_client::destinations::VIEWPORT))
}

/// The region overlay on the frozen fake display with the pointer over the fake window (`$TS` `visual-capture.test.ts`).
fn open_region_overlay(s: &mut Session) -> Result<Shot, String> {
    let settings = json!({ "UseDefaultAfterCaptureJob": false, "AfterCaptureJob": "SaveImageToFile" });
    trigger_job(&mut s.client, "capture.region", json!({ "settings": settings }))?;
    wait_for(Duration::from_secs(15), "the overlay", || {
        s.client
            .inspect("region-overlay-2")
            .ok()
            .filter(|t| t["nodes"].as_array().is_some_and(|n| !n.is_empty()))
    })?;
    // Keys and the first clicks are ignored for 500 ms after the overlay appears
    std::thread::sleep(Duration::from_millis(700));
    // The pointer ends on (121, 91), over the fake window
    for (x, y) in [(120.0, 90.0), (121.0, 91.0)] {
        s.client.call(
            "ui.hover",
            json!({ "x": x, "y": y, "viewport": "region-overlay-2" }),
        )?;
    }
    std::thread::sleep(Duration::from_millis(500));
    Ok(Shot::window("region-overlay-2"))
}

/// The defaults of `$TS` `beforeEach` of `visual-pipeline.test.ts`: the mock host is every destination, the capture name is
/// fixed, no large-file warning, the multi-file warning on and the link copied after the upload.
fn pipeline_defaults(s: &mut Session) -> Result<(), String> {
    use sx_e2e_client::service_hosts::set_application;
    use sx_e2e_client::upload_suites::use_mock_uploader;
    when_idle(&mut s.client)?;
    use_mock_uploader(&mut s.client, &s.server)?;
    // The capture's file name goes by the pipeline's own command
    sx_e2e_client::pipeline::configure_pipeline(&mut s.client, &s.personal_folder, &json!({}))?;
    set_application(
        &mut s.client,
        &[
            ("ShowLargeFileSizeWarning", json!(0)),
            ("ShowMultiUploadWarning", json!(true)),
            ("DisableUpload", json!(false)),
            ("DefaultTaskSettings.AfterUploadJob", json!("CopyURLToClipboard")),
            (
                "DefaultTaskSettings.UploadSettings.NameFormatPattern",
                json!("shot"),
            ),
            (
                "DefaultTaskSettings.UploadSettings.NameFormatPatternActiveWindow",
                json!(""),
            ),
            (
                "DefaultTaskSettings.ImageSettings.FileExistAction",
                json!("UniqueName"),
            ),
        ],
    )
}

/// The after-capture and after-upload flags of the next run (`$TS` `withFlags`).
fn with_flags(s: &mut Session, after_capture: &str, after_upload: &str) -> Result<(), String> {
    sx_e2e_client::service_hosts::set_application(
        &mut s.client,
        &[
            ("DefaultTaskSettings.AfterCaptureJob", json!(after_capture)),
            ("DefaultTaskSettings.AfterUploadJob", json!(after_upload)),
        ],
    )
}

/// A capture that stops at a dialog: the window `viewport` once it draws `marker` (`$TS` `captureToDialog`).
fn open_capture_dialog(
    s: &mut Session,
    (after_capture, after_upload): (&str, &str),
    viewport: &str,
    marker: &str,
) -> Result<Shot, String> {
    // 1. The mock host is every destination and the flags of this state are set
    pipeline_defaults(s)?;
    with_flags(s, after_capture, after_upload)?;
    // 2. One capture; it stops at the dialog this state shows
    trigger_hotkey_job(&mut s.client, "PrintScreen")?;
    wait_for_dialog(&mut s.client, viewport, marker)?;
    wait_drawn(s, viewport)?;
    Ok(Shot::window(viewport))
}

/// The window of an upload that finished with the after-upload window on (`$TS` S-PIPE-03).
fn open_after_upload(s: &mut Session) -> Result<Shot, String> {
    // 1. The mock host is every destination; the upload is followed by the result window
    pipeline_defaults(s)?;
    with_flags(
        s,
        "SaveImageToFile, UploadImageToHost",
        "CopyURLToClipboard, ShowAfterUploadWindow",
    )?;
    // 2. One capture, uploaded to the mock host; the queue is idle when the link is ready
    trigger_hotkey_job(&mut s.client, "PrintScreen")?;
    when_idle(&mut s.client)?;
    wait_for_dialog(&mut s.client, "after-upload", "s-pipe-afterupload-copy")?;
    wait_drawn(s, "after-upload")?;
    Ok(Shot::window("after-upload"))
}

/// The rows of `$TS` `visual-history.test.ts`, written into the real `History.db` before the window opens: six pictures, a
/// video, a text, a link and a favourite, on fixed days (noon) so the rows sort the same in every run.
fn seed_history(s: &Session) {
    use history_support::{Content, clear_files, favorite, item, reseed, tags, write_file};
    use std::path::Path;
    use sx_platform::history_db::HistoryItem;
    // The files of an earlier run go before this one's are written
    clear_files(s);
    // `$TS` `day(n)`: 2024-01-(1 + n) at noon
    let day = |n: u32| format!("2024-01-{:02}T12:00:00", 1 + n);
    let mut rows: Vec<HistoryItem> = Vec::new();
    // Six pictures on Imgur with a window title tag
    for i in 1..=6u32 {
        let name = format!("Capture_{i}.png");
        let path = write_file(s, &name, Content::Png);
        rows.push(HistoryItem {
            host: "Imgur".to_owned(),
            url: format!("https://i.example.com/{i}.png"),
            tags: tags(&[("WindowTitle", &format!("Window {i}"))]),
            ..item(&name, &path, &day(i - 1), "Image")
        });
    }
    // A video, a text file and a link (no file name, no file)
    let video = write_file(s, "Recording.mp4", Content::Mp4);
    rows.push(HistoryItem {
        host: "Dropbox".to_owned(),
        ..item("Recording.mp4", &video, &day(7), "File")
    });
    let note = write_file(s, "notes.txt", Content::Text);
    rows.push(HistoryItem {
        host: "Pastebin".to_owned(),
        ..item("notes.txt", &note, &day(8), "Text")
    });
    rows.push(HistoryItem {
        host: "bit.ly".to_owned(),
        url: "https://example.com/page".to_owned(),
        ..item("", Path::new(""), &day(9), "URL")
    });
    // The newest row is the favourite picture
    let fav = write_file(s, "Favourite.png", Content::Png);
    rows.push(HistoryItem {
        tags: favorite(),
        ..item("Favourite.png", &fav, &day(10), "Image")
    });
    reseed(s, &rows);
}

/// A history window over the seeded `History.db` (`$TS` `visual-history.test.ts`): the list for `image == false`, the
/// thumbnail grid for `true`. The window is photographed once its first row (or tile) is drawn.
fn open_history(s: &mut Session, image: bool) -> Result<Shot, String> {
    // The rows are written before the window asks for them
    seed_history(s);
    // The two windows have their own viewport and first element
    let (viewport, first) = if image {
        ("image-history", "s-hist-tile-0")
    } else {
        ("history", "s-hist-row-0")
    };
    history_support::open(s, image)?;
    history_support::wait_node(s, viewport, first)?;
    wait_drawn(s, viewport)?;
    Ok(Shot::window(viewport))
}

/// A standalone editor with a white 400 x 300 picture and one rectangle, at the design's window size (`$TS` S-ED-01).
fn open_editor_rectangle(s: &mut Session) -> Result<Shot, String> {
    blank(s, 400, 300)?;
    // The design's window size, so the toolbar fits on one row
    resize(&mut s.client, "editor", 1238.0, 640.0)?;
    select_tool(&mut s.client, "Rectangle")?;
    drag_image(&mut s.client, (60.0, 60.0), (220.0, 180.0))?;
    wait_drawn(s, "editor")?;
    Ok(Shot::window("editor"))
}

/// Declares one case per state and the list of the ids the suite opens (checked against the inventory by a test).
macro_rules! states {
    ($(($name:ident, $id:literal, $launch:ident, $open:expr)),+ $(,)?) => {
        $(
            #[doc = concat!("Captures `", $id, "` in both themes (a capture tool: no layout assertion).")]
            #[test]
            fn $name() {
                run_state($id, Launch::$launch, $open);
            }
        )+

        /// Every state id this suite opens.
        const OPENED: &[&str] = &[$($id),+];
    };
}

states! {
    (s_shell_01, "s-shell-01", Plain, open_main),
    (s_shell_06, "s-shell-06", Plain, open_about),
    (s_shell_09, "s-shell-09", Plain, |s| open_job(s, "ToggleActionsToolbar", "actions-toolbar")),
    (s_set_01, "s-set-01", Plain, |s| open_application_page(s, "general")),
    (s_set_01_advanced, "s-set-01-advanced", Plain, |s| open_application_page(s, "advanced")),
    (s_set_01_checklist, "s-set-01-checklist", Plain, |s| open_application_page(s, "checklist")),
    (s_set_01_clipboard_formats, "s-set-01-clipboard-formats", Plain, |s| open_application_page(s, "clipboard-formats")),
    (s_set_01_history, "s-set-01-history", Plain, |s| open_application_page(s, "history")),
    (s_set_01_integration, "s-set-01-integration", Plain, |s| open_application_page(s, "integration")),
    (s_set_01_main_window, "s-set-01-main-window", Plain, |s| open_application_page(s, "main-window")),
    (s_set_01_paths, "s-set-01-paths", Plain, |s| open_application_page(s, "paths")),
    (s_set_01_print, "s-set-01-print", Plain, |s| open_application_page(s, "print")),
    (s_set_01_proxy, "s-set-01-proxy", Plain, |s| open_application_page(s, "proxy")),
    (s_set_01_settings, "s-set-01-settings", Plain, |s| open_application_page(s, "settings")),
    (s_set_01_theme, "s-set-01-theme", Plain, |s| open_application_page(s, "theme")),
    (s_set_01_upload, "s-set-01-upload", Plain, |s| open_application_page(s, "upload")),
    (s_set_02_actions, "s-set-02-actions", Plain, |s| open_task_page(s, "actions")),
    (s_set_02_advanced, "s-set-02-advanced", Plain, |s| open_task_page(s, "advanced")),
    (s_set_02_capture_ocr, "s-set-02-capture-ocr", Plain, |s| open_task_page(s, "capture-ocr")),
    (s_set_02_capture_region, "s-set-02-capture-region", Plain, |s| open_task_page(s, "capture-region")),
    (s_set_02_capture_screen_recorder, "s-set-02-capture-screen-recorder", Plain, |s| open_task_page(s, "capture-screen-recorder")),
    (s_set_02_capture, "s-set-02-capture", Plain, |s| open_task_page(s, "capture")),
    (s_set_02_general_notifications, "s-set-02-general-notifications", Plain, |s| open_task_page(s, "general-notifications")),
    (s_set_02_general, "s-set-02-general", Plain, |s| open_task_page(s, "general")),
    (s_set_02_image_effects, "s-set-02-image-effects", Plain, |s| open_task_page(s, "image-effects")),
    (s_set_02_image_thumbnail, "s-set-02-image-thumbnail", Plain, |s| open_task_page(s, "image-thumbnail")),
    (s_set_02_image, "s-set-02-image", Plain, |s| open_task_page(s, "image")),
    (s_set_02_tools_image_editor, "s-set-02-tools-image-editor", Plain, |s| open_task_page(s, "tools-image-editor")),
    (s_set_02_tools_mouse_highlighter, "s-set-02-tools-mouse-highlighter", Plain, |s| open_task_page(s, "tools-mouse-highlighter")),
    (s_set_02_tools, "s-set-02-tools", Plain, |s| open_task_page(s, "tools")),
    (s_set_02_upload_clipboard, "s-set-02-upload-clipboard", Plain, |s| open_task_page(s, "upload-clipboard")),
    (s_set_02_upload_file_naming, "s-set-02-upload-file-naming", Plain, |s| open_task_page(s, "upload-file-naming")),
    (s_set_02_upload_filters, "s-set-02-upload-filters", Plain, |s| open_task_page(s, "upload-filters")),
    (s_set_02_upload, "s-set-02-upload", Plain, |s| open_task_page(s, "upload")),
    (s_set_02_watch_folders, "s-set-02-watch-folders", Plain, |s| open_task_page(s, "watch-folders")),
    (s_set_02_defaults, "s-set-02-defaults", Plain, |s| open_task_page(s, "general")),
    (s_dest_01, "s-dest-01", Mock, |s| open_destination_page(s, "imgur")),
    (s_cap_01, "s-cap-01", Overlay, open_region_overlay),
    (s_pipe_01, "s-pipe-01", Mock, |s| open_capture_dialog(s, ("SaveImageToFile, ShowAfterCaptureWindow", "CopyURLToClipboard"), "after-capture", "s-pipe-after-continue")),
    (s_pipe_02, "s-pipe-02", Mock, |s| open_capture_dialog(s, ("SaveImageToFile, UploadImageToHost, ShowBeforeUploadWindow", "CopyURLToClipboard"), "before-upload", "s-pipe-before-upload")),
    (s_pipe_03, "s-pipe-03", Mock, open_after_upload),
    (s_tool_02, "s-tool-02", Plain, |s| open_job(s, "ImageSplitter", "image-splitter")),
    (s_tool_03, "s-tool-03", Plain, |s| open_job(s, "ImageResizer", "image-resizer")),
    (s_tool_04, "s-tool-04", Plain, |s| open_job(s, "ImageConverter", "image-converter")),
    (s_tool_05, "s-tool-05", Plain, |s| open_job(s, "ImageWatermark", "image-watermark")),
    (s_tool_06, "s-tool-06", Plain, |s| open_job(s, "ImageThumbnailer", "image-thumbnailer")),
    (s_tool_07, "s-tool-07", Plain, |s| open_job(s, "ImageComparer", "image-comparer")),
    (s_tool_08, "s-tool-08", Plain, |s| open_job(s, "IconConverter", "icon-converter")),
    (s_tool_09, "s-tool-09", Plain, |s| open_job(s, "BackgroundRemover", "background-remover")),
    (s_tool_11, "s-tool-11", Plain, |s| open_job(s, "QRCode", "qr-code")),
    (s_tool_12, "s-tool-12", Plain, |s| open_job(s, "Metadata", "metadata-tool")),
    (s_tool_19, "s-tool-19", Plain, |s| open_job(s, "AnimatedGifTrimmer", "gif-trimmer")),
    (s_tool_20, "s-tool-20", Plain, |s| open_job(s, "HashCheck", "hash-checker")),
    (s_tool_25, "s-tool-25", Plain, |s| open_job(s, "MouseHighlighter", "mouse-highlighter")),
    (s_tool_28, "s-tool-28", Plain, |s| open_job(s, "NetworkMonitor", "network-monitor")),
    (s_tool_01, "s-tool-01", Plain, |s| open_job(s, "ImageCombiner", "image-combiner")),
    (s_upl_04, "s-upl-04", Plain, |s| open_job(s, "UploadText", "text-upload")),
    (s_com_06, "s-com-06", Plain, |s| open_job(s, "ColorPicker", "color-picker")),
    (s_pin_01, "s-pin-01", Plain, |s| open_job(s, "PinToScreen", "pin-startup")),
    (s_cap_03, "s-cap-03", Plain, |s| open_job(s, "ScrollingCapture", "scrolling-capture")),
    (s_cap_05, "s-cap-05", Plain, |s| open_job(s, "AutoCapture", "auto-capture")),
    (s_tool_24, "s-tool-24", Overlay, |s| open_job(s, "Ruler", "ruler")),
    (s_cu_01, "s-cu-01", Plain, open_custom_uploaders),
    (s_ed_01, "s-ed-01", Mock, open_editor_rectangle),
    (s_hist_01, "s-hist-01", Plain, |s| open_history(s, false)),
    (s_hist_02, "s-hist-02", Plain, |s| open_history(s, true)),
}

/// The ids the suite opens are real Electron states (a typo would capture a picture nothing compares).
#[test]
fn every_opened_id_is_an_electron_state() {
    let manifest = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/e2e/layout_parity/states.json"),
    )
    .expect("the state inventory");
    let states: serde_json::Value = serde_json::from_str(&manifest).expect("valid JSON");
    // Every id the suite opens must be one row of the inventory with a capture opener
    for id in OPENED {
        let row = states
            .as_array()
            .expect("an array")
            .iter()
            .find(|r| r["id"] == *id)
            .unwrap_or_else(|| panic!("{id} is not in the inventory"));
        assert_eq!(
            row["capture"], true,
            "{id} is in the suite but the inventory says it is not captured"
        );
    }
}

/// Covers: [UI-P-1-03] Both screenshot calls state the display scale of the picture they return, so a capture never has to
/// guess it from the picture: `ui.screenshot` (main window) and `app.windowshot` (every other window) carry `scale`, and the
/// picture's width and height divided by that scale are the window's size in points (the main window is resized to a size
/// the test chooses, so the expected value does not come from the app).
#[test]
fn ui_p_1_03_a_screenshot_reply_states_its_display_scale() {
    let mut s = Session::start(&options(Launch::Plain)).expect("the app starts");
    // The main window as it starts, drawn
    when_idle(&mut s.client).expect("the app is idle");
    wait_drawn(&mut s, "main").expect("the main window is drawn");
    // A size in points that no default window has, so a wrong scale cannot match by luck
    s.client
        .call("ui.resize", json!({ "width": 777, "height": 555 }))
        .expect("the main window resizes");
    let _ = s.client.settle(Duration::from_secs(5));
    std::thread::sleep(Duration::from_millis(800));
    let main = s
        .client
        .call("ui.screenshot", json!({ "viewport": "main" }))
        .expect("a main window screenshot");
    // A second window, photographed by the other call
    open_about(&mut s).expect("the About window opens");
    let about = s
        .client
        .call("app.windowshot", json!({ "viewport": "about" }))
        .expect("an About window screenshot");
    s.close();
    // The reply names the scale (a number, never absent)
    let scale = main["scale"].as_f64().expect("ui.screenshot says its scale");
    assert!(scale >= 1.0, "scale {scale}");
    // The scale of the two calls is the one display's
    assert_eq!(
        about["scale"].as_f64(),
        Some(scale),
        "app.windowshot says another scale"
    );
    // The picture's size over the scale is the size the window was given, in points
    let (width, height) = (
        main["width"].as_f64().expect("a width"),
        main["height"].as_f64().expect("a height"),
    );
    assert_eq!(
        (width / scale, height / scale),
        (777.0, 555.0),
        "{width}x{height} px at scale {scale}"
    );
}

/// The windows whose pictures the review could not trust (wallpaper or other apps in them): viewport, and the command that
/// opens each one.
#[allow(clippy::type_complexity)]
const PICTURE_WINDOWS: [(&str, fn(&mut Session) -> Result<(), String>); 6] = [
    ("ruler", |s| {
        trigger_job(&mut s.client, "jobs.run", json!({ "job": "Ruler" })).map(|_| ())
    }),
    ("scrolling-capture", |s| {
        trigger_job(&mut s.client, "jobs.run", json!({ "job": "ScrollingCapture" })).map(|_| ())
    }),
    ("remote-storage", |s| {
        s.client
            .call("tray.pick", json!({ "id": "tool:RemoteStorageBrowser" }))
            .map(|_| ())
    }),
    ("viewer", |s| {
        // A 320x200 picture of one colour, written where the app can read it
        let file = s.personal_folder.join("visual-inputs").join("viewer.png");
        let data = [200_u8, 120, 40, 255].repeat(320 * 200);
        let png = sx_e2e_client::png::encode_png(
            &sx_e2e_client::png::Rgba::new(320, 200, data).expect("a pixel buffer"),
        )?;
        std::fs::create_dir_all(file.parent().expect("a folder")).map_err(|e| e.to_string())?;
        std::fs::write(&file, png).map_err(|e| e.to_string())?;
        trigger_job(&mut s.client, "viewer.open", json!({ "file": file })).map(|_| ())
    }),
    ("print-options", |s| {
        trigger_job(&mut s.client, "print.edit_settings", json!({})).map(|_| ())
    }),
    ("quick-task-editor", |s| {
        trigger_job(&mut s.client, "quick_tasks.open_editor", json!({})).map(|_| ())
    }),
];

/// `app.windowshot` of `viewport`: the decoded picture and the reply (scale, outer rectangle).
fn window_picture(s: &mut Session, viewport: &str) -> Result<(sx_e2e_client::png::Rgba, Value), String> {
    let reply = s.client.call("app.windowshot", json!({ "viewport": viewport }))?;
    let bytes = sx_e2e_client::client::scaled_png(&reply)?.0;
    Ok((sx_e2e_client::png::decode_png(&bytes)?, reply))
}

/// The share (0 to 1) of the picture's pixels for which `test(r, g, b)` holds.
fn share_of(picture: &sx_e2e_client::png::Rgba, test: impl Fn(u8, u8, u8) -> bool) -> f64 {
    let mut hits = 0_usize;
    // Every pixel is one RGBA quadruple
    for pixel in picture.data().as_chunks::<4>().0 {
        // A pixel the test accepts counts
        if test(pixel[0], pixel[1], pixel[2]) {
            hits += 1;
        }
    }
    hits as f64 / (picture.width() as usize * picture.height() as usize).max(1) as f64
}

/// Covers: [UI-P-2-01] `app.windowshot` returns the window's own pixels at exactly the window's size: each of the six windows
/// the review could not photograph is resized to a size the test chooses (800 x 520 points), and its picture is exactly that
/// size times the scale, with less than 20 % of it the desktop wallpaper blue (the plan's test for "the wallpaper fooled the
/// first pass").
#[test]
fn ui_p_2_01_a_window_picture_is_the_window_and_only_the_window() {
    let mut s = Session::start(&options(Launch::Plain)).expect("the app starts");
    when_idle(&mut s.client).expect("the app is idle");
    wait_drawn(&mut s, "main").expect("the main window is drawn");
    // Every window is opened and photographed in turn; the earlier ones stay open behind it
    for (viewport, open) in PICTURE_WINDOWS {
        open(&mut s).unwrap_or_else(|e| panic!("{viewport}: it did not open: {e}"));
        wait_drawn(&mut s, viewport).unwrap_or_else(|e| panic!("{viewport}: it was not drawn: {e}"));
        // A size the test chooses, so the expected size does not come from the app
        s.client
            .call(
                "ui.resize",
                json!({ "width": 800, "height": 520, "viewport": viewport }),
            )
            .unwrap_or_else(|e| panic!("{viewport}: it did not resize: {e}"));
        let _ = s.client.settle(Duration::from_secs(5));
        std::thread::sleep(Duration::from_millis(800));
        let (picture, reply) =
            window_picture(&mut s, viewport).unwrap_or_else(|e| panic!("{viewport}: no window picture: {e}"));
        let scale = reply["scale"].as_f64().expect("scale");
        // Exactly the window's size
        assert_eq!(
            (picture.width(), picture.height()),
            ((800.0 * scale) as u32, (520.0 * scale) as u32),
            "{viewport}: the picture is not 800 x 520 points at scale {scale}"
        );
        // Not the wallpaper: the blue of the desktop picture is under 20 % of the pixels
        let blue = share_of(&picture, |r, g, b| b > 150 && r < 120 && g > 90);
        assert!(
            blue < 0.2,
            "{viewport}: {:.0} % of the picture is wallpaper blue",
            blue * 100.0
        );
    }
    s.close();
}

/// Covers: [UI-P-2-02] Another app's window in front of the one being photographed does not show in its picture: a magenta
/// window (a separate process, above every window level the app can set) is placed over the About window, and the picture
/// of About has the same size as before and under 1 % magenta pixels.
#[test]
fn ui_p_2_02_a_window_covered_by_another_app_is_photographed_whole() {
    use std::io::{BufRead, BufReader};
    use std::process::{Command, Stdio};
    let mut s = Session::start(&options(Launch::Plain)).expect("the app starts");
    open_about(&mut s).expect("the About window opens");
    // The window alone: its size and where it sits on the screen (points: x, y, width, height)
    let (alone, reply) = window_picture(&mut s, "about").expect("a picture of About");
    let outer: Vec<f64> = reply["outer"]
        .as_array()
        .expect("the reply says where the window is")
        .iter()
        .map(|v| v.as_f64().expect("a number"))
        .collect();
    // The covering window: a separate process, so it is another app's window to the window server
    let helper = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/e2e/support/occluder.swift");
    let mut cover = Command::new("swift")
        .arg(&helper)
        .args(outer.iter().map(|v| v.round().to_string()))
        .stdout(Stdio::piped())
        .spawn()
        .expect("`swift` runs the covering window");
    // The helper prints `ready` once its window is up (the first run compiles it, which takes a few seconds)
    let mut line = String::new();
    BufReader::new(cover.stdout.take().expect("stdout"))
        .read_line(&mut line)
        .expect("the helper's first line");
    // Give the window server time to put it on the screen
    std::thread::sleep(Duration::from_millis(800));
    let covered = window_picture(&mut s, "about");
    // The helper is this test's own process: it ends here, whatever the picture says
    let _ = cover.kill();
    let _ = cover.wait();
    s.close();
    assert_eq!(line.trim(), "ready", "the covering window did not start");
    let (covered, _) = covered.expect("a picture of the covered window");
    // Same size as the window alone
    assert_eq!(
        (covered.width(), covered.height()),
        (alone.width(), alone.height()),
        "the covered window has another size"
    );
    // None of the covering window's colour (255, 0, 255) is in it
    let magenta = share_of(&covered, |r, g, b| r > 240 && g < 30 && b > 240);
    assert!(
        magenta < 0.01,
        "{:.0} % of the picture is the covering window",
        magenta * 100.0
    );
}

/// Covers: [UI-P-2-03] A picture of an element is that element: the New image dialog of the editor (`s-ed-03`) is cropped out
/// of the editor window, and the file is as large as the element's bounds in `ui.inspect` (times the scale).
#[test]
fn ui_p_2_03_an_element_picture_is_the_size_of_the_element() {
    let mut s = Session::start(&options(Launch::Plain)).expect("the app starts");
    when_idle(&mut s.client).expect("the app is idle");
    // The editor opens on its start screen; "new image" opens the dialog
    trigger_job(&mut s.client, "editor.open", json!({})).expect("the editor opens");
    wait_drawn(&mut s, "editor").expect("the editor is drawn");
    // The start screen builds its buttons over a few frames: wait for the one to click
    wait_for(Duration::from_secs(10), "the new image button", || {
        let tree = s.client.inspect("editor").ok()?;
        tree["nodes"]
            .as_array()?
            .iter()
            .find(|n| n["id"] == "editor-start-new")
            .map(|_| ())
    })
    .expect("the start screen shows");
    // The button is in the editor window, not the main one
    s.client
        .call(
            "ui.clickId",
            json!({ "id": "editor-start-new", "viewport": "editor" }),
        )
        .expect("the new image button");
    let _ = s.client.settle(Duration::from_secs(5));
    let dialog = wait_for(Duration::from_secs(10), "the New image dialog", || {
        let tree = s.client.inspect("editor").ok()?;
        tree["nodes"]
            .as_array()?
            .iter()
            .find(|n| n["id"] == "s-ed-03")
            .map(|n| n["bounds"].clone())
    })
    .expect("the dialog shows");
    let dir = std::env::temp_dir().join(format!("ui-p-2-03-{}", std::process::id()));
    let meta = capture(
        &mut s.client,
        &dir,
        "s-ed-03",
        Theme::Dark,
        &Shot::element("editor", "s-ed-03"),
    )
    .expect("the element picture");
    s.close();
    std::fs::remove_dir_all(&dir).ok();
    // The picture's size in points is the element's size in points
    let (w, h) = (
        dialog[2].as_f64().expect("x1") - dialog[0].as_f64().expect("x0"),
        dialog[3].as_f64().expect("y1") - dialog[1].as_f64().expect("y0"),
    );
    let logical = (
        meta["logical"][0].as_f64().expect("logical width"),
        meta["logical"][1].as_f64().expect("logical height"),
    );
    assert_eq!(logical, (w.round(), h.round()), "the picture is not the dialog");
}

/// Covers: [UI-P-2-04] A window that is not on the screen is an error, never a picture of something else.
#[test]
fn ui_p_2_04_a_window_that_is_not_open_is_an_error() {
    let mut s = Session::start(&options(Launch::Plain)).expect("the app starts");
    when_idle(&mut s.client).expect("the app is idle");
    let answer = s
        .client
        .call("app.windowshot", json!({ "viewport": "no-such-window" }));
    s.close();
    // An error, not a picture
    assert!(answer.is_err(), "a picture came back: {answer:?}");
}
