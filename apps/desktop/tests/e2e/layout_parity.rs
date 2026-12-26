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
use sx_e2e_client::editor::{
    answer_dialog, blank, click_image, drag_image, fill_number, put_clipboard_image, resize, select_tool,
    write_png,
};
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

/// The SFTP servers of the states that browse one. They stay up while the state's pictures are taken and stop when its session
/// ends (`run_state` clears the list; a `sshd` left behind would outlive the test).
static SFTP_HOSTS: std::sync::Mutex<Vec<sx_e2e_client::sftp_host::SftpHost>> =
    std::sync::Mutex::new(Vec::new());

/// How the app is started for a state.
#[derive(Clone, Copy)]
enum Launch {
    /// The app as it starts: no fake screen, no mock host.
    Plain,
    /// The one-display fake screen (captures return a fixed picture) and provider hosts answering from the mock host.
    Mock,
    /// The fake screen of two displays, the second at a negative origin, with one fake desktop window (the region overlay).
    Overlay,
    /// The one-display fake screen and a PATH that holds no program, so no FFmpeg is found (the old driver's `noffmpeg` launch).
    NoFfmpeg,
    /// The scripted update feed (`SHAREX_E2E_FAKE_UPDATE`): the release feed offers a newer version.
    Update,
    /// The scripted update feed answers "up to date", as the old About picture shows (`SHAREX_E2E_FAKE_UPDATE`).
    UpToDate,
    /// The start screen opens first (`SHAREX_E2E_START_SCREEN`) over a fake OS integration registry, so the run-at-startup
    /// switch never touches the real login items of this machine.
    StartScreen,
    /// The one-display fake screen, the scripted scroll page (`SHAREX_E2E_FAKE_SCROLL`) and a 5 s scroll delay, so a capture
    /// keeps running (and its border stays up) for about 25 s.
    Scrolling,
    /// The permission answers the old checklist picture shows: Screen Recording refused, Accessibility granted, Input
    /// Monitoring unknown (`SHAREX_E2E_PERMISSIONS`).
    Permissions,
    /// One fake display of 300 x 200, the first display of the old picture run (`s-cap-02` was taken on it).
    Picker,
    /// One fake desktop window (`SHAREX_E2E_FAKE_WINDOWS`), so the window tools never list what is open on this Mac.
    Windows,
    /// The one-display fake screen of 320 x 200 (`single`): the frozen screen behind the old ruler picture.
    Single,
}

/// A layout folder with that one display at the origin: the picture of display 1 of the `negative-origin` fixture.
fn picker_layout() -> String {
    // Written on each launch under `target/`, so the committed fixtures stay the generated ones
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/e2e/picker-layout");
    std::fs::create_dir_all(&folder).expect("the layout folder");
    let picture = sx_e2e_client::editor::layout("negative-origin").join("display-1.png");
    std::fs::copy(picture, folder.join("display-1.png")).expect("the display picture");
    let bounds = json!({ "x": 0, "y": 0, "width": 300, "height": 200 });
    let layout = json!({ "displays": [{
        "id": "1", "name": "Fake 1", "bounds": bounds, "workArea": bounds,
        "scaleFactor": 1, "isPrimary": true, "image": "display-1.png",
    }] });
    std::fs::write(folder.join("layout.json"), layout.to_string()).expect("the layout file");
    folder
        .canonicalize()
        .expect("exists")
        .to_string_lossy()
        .into_owned()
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
        Launch::Permissions => SessionOptions {
            app: app.into(),
            env: vec![(
                "SHAREX_E2E_PERMISSIONS".to_owned(),
                r#"{"screen-recording":"denied","accessibility":"granted","input-monitoring":"unknown"}"#
                    .to_owned(),
            )],
            ..SessionOptions::default()
        },
        // The same launch the upload suites use, so the pipeline states match their E2E suites
        Launch::Mock => sx_e2e_client::upload_suites::options(app, true).expect("the options"),
        // The one-display screen, and an empty folder as the PATH
        Launch::NoFfmpeg => {
            let empty = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/e2e/empty-path");
            std::fs::create_dir_all(&empty).expect("the empty PATH folder");
            SessionOptions {
                app: app.into(),
                env: vec![
                    ("SHAREX_E2E_FAKE_CAPTURE".to_owned(), layout("single")),
                    (
                        "PATH".to_owned(),
                        empty
                            .canonicalize()
                            .expect("exists")
                            .to_string_lossy()
                            .into_owned(),
                    ),
                ],
                ..SessionOptions::default()
            }
        }
        Launch::StartScreen => SessionOptions {
            app: app.into(),
            env: vec![
                ("SHAREX_E2E_START_SCREEN".to_owned(), "1".to_owned()),
                ("SHAREX_E2E_FAKE_INTEGRATION".to_owned(), "1".to_owned()),
            ],
            ..SessionOptions::default()
        },
        // The feed offers the default scripted release (99.0.0)
        Launch::Update => SessionOptions {
            app: app.into(),
            env: vec![("SHAREX_E2E_FAKE_UPDATE".to_owned(), "{}".to_owned())],
            ..SessionOptions::default()
        },
        // The feed says the app is current, so the About window's update card reads "ShareX is up to date."
        Launch::UpToDate => SessionOptions {
            app: app.into(),
            env: vec![(
                "SHAREX_E2E_FAKE_UPDATE".to_owned(),
                r#"{"check":"up-to-date"}"#.to_owned(),
            )],
            ..SessionOptions::default()
        },
        Launch::Scrolling => SessionOptions {
            app: app.into(),
            env: vec![
                ("SHAREX_E2E_FAKE_CAPTURE".to_owned(), layout("single")),
                ("SHAREX_E2E_FAKE_SCROLL".to_owned(), "1".to_owned()),
            ],
            // The options live in the capture settings of the default task (original `TaskSettingsCapture`)
            seed: vec![(
                "ApplicationConfig.json".to_owned(),
                json!({ "DefaultTaskSettings": { "CaptureSettings": { "ScrollingCaptureOptions": { "ScrollDelay": 5000 } } } })
                    .to_string(),
            )],
            ..SessionOptions::default()
        },
        Launch::Single => SessionOptions {
            app: app.into(),
            env: vec![("SHAREX_E2E_FAKE_CAPTURE".to_owned(), layout("single"))],
            ..SessionOptions::default()
        },
        Launch::Windows => SessionOptions {
            app: app.into(),
            env: vec![("SHAREX_E2E_FAKE_WINDOWS".to_owned(), FAKE_WINDOWS.to_owned())],
            ..SessionOptions::default()
        },
        Launch::Picker => SessionOptions {
            app: app.into(),
            env: vec![("SHAREX_E2E_FAKE_CAPTURE".to_owned(), picker_layout())],
            ..SessionOptions::default()
        },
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
        for (n, theme) in [Theme::Dark, Theme::Light].into_iter().enumerate() {
            // The panel of the monitor test hides 3 s after the last movement of the pointer; two pictures can take longer
            if shot.viewport == "monitor-test" {
                s.client.call(
                    "ui.hover",
                    json!({ "viewport": shot.viewport, "x": 400 + 20 * n, "y": 300 }),
                )?;
            }
            capture(&mut s.client, &dir, id, theme, &shot)?;
        }
        Ok(())
    })();
    s.close();
    // The servers of this state stop with its app
    SFTP_HOSTS.lock().unwrap_or_else(|e| e.into_inner()).clear();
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

/// The screen colour picker over the frozen 300 x 200 screen with the pointer at (41, 31) (`$TS` `visual-capture.test.ts`).
fn open_screen_picker(s: &mut Session) -> Result<Shot, String> {
    trigger_job(&mut s.client, "jobs.run", json!({ "job": "ScreenColorPicker" }))?;
    wait_drawn(s, "screen-color-picker")?;
    // Two moves, as the old test made them
    for (x, y) in [(40.0, 30.0), (41.0, 31.0)] {
        s.client.call(
            "ui.hover",
            json!({ "x": x, "y": y, "viewport": "screen-color-picker" }),
        )?;
    }
    std::thread::sleep(Duration::from_millis(500));
    Ok(Shot::window("screen-color-picker"))
}

/// The update question: a check on the scripted feed (the old driver advanced the fake clock by a minute for the first automatic check).
fn open_update_question(s: &mut Session) -> Result<Shot, String> {
    trigger_job(&mut s.client, "update.check", json!({ "manual": false }))?;
    wait_drawn(s, "update-message")?;
    Ok(Shot::window("update-message"))
}

/// The scroll border (`$TS` S-CAP-04) while a capture of a 300 x 168 region runs on the scripted page: the frame around the region.
fn open_scroll_border(s: &mut Session) -> Result<Shot, String> {
    trigger_job(&mut s.client, "jobs.run", json!({ "job": "ScrollingCapture" }))?;
    // 1. The region overlay is up: the capture asks where to scroll
    wait_for(Duration::from_secs(15), "the overlay", || {
        s.client
            .inspect("region-overlay-1")
            .ok()
            .filter(|t| t["nodes"].is_array())
    })?;
    // 2. Keys and the first clicks are ignored for 500 ms after the overlay appears
    std::thread::sleep(Duration::from_millis(700));
    // 3. The region is 300 x 168 (the size of the old picture, which is the window without its title bar)
    s.client.call(
        "ui.drag",
        json!({ "from": { "x": 10.0, "y": 10.0 }, "to": { "x": 310.0, "y": 178.0 }, "viewport": "region-overlay-1", "modifiers": [] }),
    )?;
    // 4. The border window is up around it while the capture scrolls (it only paints a frame: it has no element to wait for)
    wait_for(Duration::from_secs(20), "the scroll-border window", || {
        s.client.inspect("scroll-border").ok().map(|_| ())
    })?;
    // The window is placed and painted over a few frames
    std::thread::sleep(Duration::from_millis(1000));
    Ok(Shot::window("scroll-border"))
}

/// The image viewer on a 320 x 200 grey file (`$TS` `visual-editor` S-VIEW-01): the viewer fills the display, the picture keeps its size.
fn open_viewer_on_a_grey_picture(s: &mut Session) -> Result<Shot, String> {
    // 1. The 320 x 200 grey file the old picture was taken of
    let file = s.personal_folder.join("visual-inputs").join("viewer.png");
    sx_e2e_client::editor::write_png(&file, 320, 200, [128, 128, 128, 255])?;
    trigger_job(
        &mut s.client,
        "viewer.open",
        json!({ "file": file.to_string_lossy() }),
    )?;
    // 2. The viewer is open once its probe says so and it has a rectangle
    wait_for(Duration::from_secs(15), "the viewer opens", || {
        let state = s.client.call("viewer.probe", json!({})).ok()?;
        // The window has drawn once it reports its rectangle
        (state["open"] == true && state["window"].is_array()).then_some(())
    })?;
    // 3. The picture is decoded and painted over a few frames
    let _ = s.client.settle(Duration::from_secs(5));
    std::thread::sleep(Duration::from_millis(1000));
    Ok(Shot::window("viewer"))
}

/// The window of a job (`$TS` `triggerJob` + `windowPage`).
fn open_job(s: &mut Session, job: &str, viewport: &str) -> Result<Shot, String> {
    trigger_job(&mut s.client, "jobs.run", json!({ "job": job }))?;
    wait_drawn(s, viewport)?;
    Ok(Shot::window(viewport))
}

/// The window of `shot` resized to the size the old picture was taken at (decision D1: the default size stays the `$TS` default
/// and the harness resizes before the shot; the old harness did the same). The window lays out again before it is photographed.
fn at_size(s: &mut Session, shot: Shot, (width, height): (f64, f64)) -> Result<Shot, String> {
    resize(&mut s.client, &shot.viewport, width, height)?;
    wait_drawn(s, &shot.viewport)?;
    Ok(shot)
}

/// The main window as it starts: the empty hotkey state.
fn open_main(s: &mut Session) -> Result<Shot, String> {
    wait_drawn(s, "main")?;
    Ok(Shot::window("main"))
}

/// The main window with the two captures of `visual-shell.test.ts` (`$TS` S-SHELL-01a): a fixed name `shot`, so the tiles read
/// `shot.png` and `shot (0).png`.
fn open_main_with_two_tiles(s: &mut Session) -> Result<Shot, String> {
    wait_drawn(s, "main")?;
    sx_e2e_client::main_window::capture_tiles(&mut s.client, &s.personal_folder, 2)?;
    Ok(Shot::window("main"))
}

/// The rail of the main window on its own (`$TS` S-SHELL-02: the element `s-shell-02`).
fn open_main_rail(s: &mut Session) -> Result<Shot, String> {
    wait_drawn(s, "main")?;
    Ok(Shot::element("main", "s-shell-02"))
}

/// The Tools flyout of the main window (`$TS` S-SHELL-03: click Tools, then the element `s-shell-03`).
fn open_tools_flyout(s: &mut Session) -> Result<Shot, String> {
    wait_drawn(s, "main")?;
    s.client.click_id("s-main-nav-tools")?;
    // The flyout is open once its card has a rectangle
    wait_for(Duration::from_secs(10), "the tools flyout", || {
        let tree = s.client.inspect("main").ok()?;
        // The card has a rectangle once it is laid out
        sx_e2e_client::main_window::node_in(&tree, "s-shell-03").filter(|n| n["bounds"].is_array())?;
        Some(())
    })?;
    Ok(Shot::element("main", "s-shell-03"))
}

/// The custom uploader window (`$TS` `nav-custom-uploaders`), with the empty library.
fn open_custom_uploaders(s: &mut Session) -> Result<Shot, String> {
    sx_e2e_client::custom_uploaders::open_window(&mut s.client)?;
    wait_drawn(s, sx_e2e_client::custom_uploaders::VIEWPORT)?;
    Ok(Shot::window(sx_e2e_client::custom_uploaders::VIEWPORT))
}

/// The uploader of the old driver's pictures (`driver/states.py` `CU_ITEM`), set as the active one of every type.
fn seed_mock_host(s: &mut Session) -> Result<(), String> {
    sx_e2e_client::custom_uploaders::seed_library(
        &mut s.client,
        &[json!({
            "Version": "20.0.0",
            "Name": "Mock host",
            "DestinationType": "ImageUploader, FileUploader, TextUploader",
            "RequestMethod": "POST",
            "RequestURL": "https://example.com/upload",
            "Body": "MultipartFormData",
            "FileFormName": "file",
            "URL": "{json:link}",
        })],
    )
}

/// The custom uploader window with the mock uploader selected on the tab `tab`.
fn open_mock_host(s: &mut Session, tab: &str) -> Result<Shot, String> {
    use sx_e2e_client::custom_uploaders::{click, id};
    seed_mock_host(s)?;
    let shot = open_custom_uploaders(s)?;
    // The row of the library, then the tab of the editor
    click(&mut s.client, &id("item-0"))?;
    click(&mut s.client, &id(tab))?;
    wait_drawn(s, sx_e2e_client::custom_uploaders::VIEWPORT)?;
    Ok(shot)
}

/// The URL syntax test of the mock uploader (`$TS` S-CU-01a), cut to its card: the old picture is the 560 x 476 card.
fn open_url_syntax_test(s: &mut Session) -> Result<Shot, String> {
    use sx_e2e_client::custom_uploaders::{OVERLAY, VIEWPORT, click, id, wait_node};
    open_mock_host(s, "tab-response")?;
    // The button of the Response tab opens the overlay; the picture is its card only
    click(&mut s.client, &id("test-syntax"))?;
    wait_node(&mut s.client, OVERLAY)?;
    wait_drawn(s, VIEWPORT)?;
    Ok(Shot::element(VIEWPORT, OVERLAY))
}

/// The About window, opened from the main window's rail (`$TS` `visual-shell.test.ts`).
fn open_about(s: &mut Session) -> Result<Shot, String> {
    wait_drawn(s, "main")?;
    s.client.click_id("s-main-nav-about")?;
    wait_drawn(s, "about")?;
    Ok(Shot::window("about"))
}

/// The welcome window (`$TS` S-SHELL-05): opened first by the launch.
fn open_start_screen(s: &mut Session) -> Result<Shot, String> {
    wait_drawn(s, "start-screen")?;
    // The old picture shows "Run ShareX when macOS starts" on: the in-memory integration starts off, so the switch is clicked
    s.client.call(
        "ui.clickId",
        json!({ "id": "s-start-startup", "viewport": "start-screen" }),
    )?;
    s.client.settle(Duration::from_secs(5))?;
    Ok(Shot::window("start-screen"))
}

/// Debug > Show debug log (`$TS` S-SHELL-07).
fn open_debug_log(s: &mut Session) -> Result<Shot, String> {
    wait_drawn(s, "main")?;
    s.client.click_id("s-main-nav-debug")?;
    // The entry id follows the menu model's `debug:show-log`
    let entry = wait_for(Duration::from_secs(10), "the Debug menu", || {
        s.client.inspect("main").ok().and_then(|tree| {
            sx_e2e_client::screens::test_ids_in(&tree)
                .into_iter()
                .find(|id| id.starts_with("s-main-menu-") && id.ends_with("show-log"))
        })
    })?;
    s.client.click_id(&entry)?;
    wait_drawn(s, "debug-log")?;
    Ok(Shot::window("debug-log"))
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

/// The default task settings window (no Task page, no override cards) on the page it opens on: the old picture `s-set-02-defaults`.
fn open_default_task_page(s: &mut Session) -> Result<Shot, String> {
    // 1. The window from the main window's navigation entry
    settings_sweep::open_window(s, &settings_sweep::TASK)?;
    // 2. Its first page is General
    wait_drawn(s, "task-settings")?;
    Ok(Shot::window("task-settings"))
}

/// The Checklist card of the Application settings window, cropped to the card (old picture `s-new-02`).
fn open_checklist_card(s: &mut Session) -> Result<Shot, String> {
    open_application_page(s, "checklist")?;
    wait_id(s, "settings", "s-card-checklist")?;
    wait_drawn(s, "settings")?;
    Ok(Shot::element("settings", "s-card-checklist"))
}

/// The Hotkey settings window with the five default workflows and the first row chosen (old picture `s-set-03`).
fn open_hotkey_settings(s: &mut Session) -> Result<Shot, String> {
    // 1. The window from the rail
    wait_drawn(s, "main")?;
    click_in(s, "main", "s-main-nav-window-hotkey-settings")?;
    wait_id(s, "hotkey-settings", "s-hotkeys-add")?;
    // 2. The five default workflows in every run
    click_in(s, "hotkey-settings", "s-hotkeys-reset")?;
    click_in(s, "hotkey-settings", "s-hotkeys-reset-confirm")?;
    wait_id(s, "hotkey-settings", "s-hotkeys-row-4")?;
    // 3. The first row chosen
    click_in(s, "hotkey-settings", "s-hotkeys-row-0")?;
    wait_drawn(s, "hotkey-settings")?;
    Ok(Shot::window("hotkey-settings"))
}

/// The *Add clipboard format* card of the Application settings window, cropped to the card (old picture `s-set-01a`).
fn open_format_card(s: &mut Session) -> Result<Shot, String> {
    // 1. The window on the clipboard formats page
    open_application_page(s, "clipboard-formats")?;
    // 2. Add opens the card
    click_in(s, "settings", "s-format-add")?;
    wait_id(s, "settings", "s-set-01a")?;
    wait_drawn(s, "settings")?;
    Ok(Shot::element("settings", "s-set-01a"))
}

/// An overlay of the default task settings window: the window on `page`, the button `opener` pressed (a button below the fold is brought into
/// view first) and the overlay card `card` cropped (old pictures `s-set-02a` to `s-set-02d`, cut to the card).
fn open_task_overlay(s: &mut Session, page: &str, (opener, card): (&str, &str)) -> Result<Shot, String> {
    // 1. The window and its page
    settings_sweep::open_window(s, &settings_sweep::TASK)?;
    settings_sweep::goto_page(s, &settings_sweep::TASK, page)?;
    // 2. The button that opens the overlay
    settings_sweep::reveal(s, &settings_sweep::TASK, opener)?;
    click_in(s, "task-settings", opener)?;
    // 3. The card is open and drawn
    wait_id(s, "task-settings", card)?;
    wait_drawn(s, "task-settings")?;
    Ok(Shot::element("task-settings", card))
}

/// Clicks the widget `id` of the window `viewport` and lets the app settle.
fn click_in(s: &mut Session, viewport: &str, id: &str) -> Result<(), String> {
    s.client
        .call("ui.clickId", json!({ "id": id, "viewport": viewport }))?;
    // A click that opens a window or a page draws over a few frames; the settle is best effort
    let _ = s.client.settle(Duration::from_secs(5));
    Ok(())
}

/// Waits until `viewport` draws the element `id`.
fn wait_id(s: &mut Session, viewport: &str, id: &str) -> Result<(), String> {
    history_support::wait_node(s, viewport, id).map(|_| ())
}

/// The Task settings window of one workflow, on `page` (`task` is the page it opens on): Hotkey settings with the five default
/// workflows, the first row, Edit (`$TS` S-SET-02; the Default task settings window has no Task page).
fn open_workflow_task_page(s: &mut Session, page: &str) -> Result<Shot, String> {
    // 1. The Hotkey settings window from the rail
    wait_drawn(s, "main")?;
    click_in(s, "main", "s-main-nav-window-hotkey-settings")?;
    wait_id(s, "hotkey-settings", "s-hotkeys-add")?;
    // 2. The five default workflows, so the first row is "Capture region" in every run
    click_in(s, "hotkey-settings", "s-hotkeys-reset")?;
    click_in(s, "hotkey-settings", "s-hotkeys-reset-confirm")?;
    wait_id(s, "hotkey-settings", "s-hotkeys-row-4")?;
    // 3. The first workflow's own window
    click_in(s, "hotkey-settings", "s-hotkeys-row-0")?;
    click_in(s, "hotkey-settings", "s-hotkeys-edit")?;
    wait_id(s, "task-settings", "s-task-nav-search")?;
    // 4. The page, by its navigation row `t-<page>` (the window opens on `t-task`)
    if page != "task" {
        settings_sweep::goto_page(s, &settings_sweep::TASK, &format!("t-{page}"))?;
        // 5. A page below the fold was reached through the search box: the box keeps the keyboard focus and the pointer rests on the
        // first row. The old picture has neither (its driver clicked the row in the scrolled list), so a click on the empty top
        // margin of the page takes both away
        s.client.call(
            "ui.click",
            json!({ "x": 930.0, "y": 10.0, "viewport": "task-settings" }),
        )?;
    }
    wait_drawn(s, "task-settings")?;
    Ok(Shot::window("task-settings"))
}

/// The tip toast with the text of `$TS` `visual-shell.test.ts` (S-SHELL-08), kept on screen: a failed window capture says this.
fn open_toast(s: &mut Session) -> Result<Shot, String> {
    // The duration is long and the fade zero, so the picture is taken while the toast is fully visible
    trigger_job(
        &mut s.client,
        "notifications.show_tip",
        json!({
            "text": "Unable to find a window with specified window title",
            "settings": { "toastWindowDuration": 60.0, "toastWindowFadeDuration": 0.0 },
        }),
    )?;
    wait_drawn(s, "toast")?;
    Ok(Shot::window("toast"))
}

/// The select dialog with the content of the old picture (S-COM-05): "Choose a preset", the message and three options.
fn open_select_dialog(s: &mut Session) -> Result<Shot, String> {
    // The hook queues the prompt through the shell, as an uploader's question would be
    s.client.call(
        "prompts.select",
        json!({
            "title": "Choose a preset",
            "message": "Which one should be used?",
            "options": [
                { "id": "alpha", "label": "Alpha" },
                { "id": "beta", "label": "Beta" },
                { "id": "gamma", "label": "Gamma" },
            ],
        }),
    )?;
    wait_id(s, "dialog", "s-com-05-opt-0")?;
    Ok(Shot::window("dialog"))
}

/// One question of the uploaders (`upload.dialog.ask`) with the content of the old picture, shown in the dialog window; the shot is
/// taken once `ready` is on screen.
fn open_upload_question(
    s: &mut Session,
    (kind, payload): (&str, Value),
    ready: &str,
) -> Result<Shot, String> {
    // The hook asks the question as an upload thread would and answers at once with the id of the waiting question
    s.client
        .call("upload.dialog.ask", json!({ "kind": kind, "payload": payload }))?;
    wait_id(s, "dialog", ready)?;
    Ok(Shot::window("dialog"))
}

/// The Send email window of the old picture (S-DEST-03): no address yet, subject "Shot", the message "Screenshot is attached.".
fn open_email_window(s: &mut Session) -> Result<Shot, String> {
    let payload = json!({ "to": "", "subject": "Shot", "body": "Screenshot is attached." });
    open_upload_question(s, ("email-upload", payload), "s-dest-03-to")
}

/// The YouTube options window of the old picture (S-DEST-04): the title "clip", the visibility "Unlisted".
fn open_youtube_window(s: &mut Session) -> Result<Shot, String> {
    let payload = json!({ "title": "clip", "description": "", "visibility": "Unlisted" });
    open_upload_question(s, ("youtube-options", payload), "s-dest-04-title")
}

/// The server identity window of the old picture (S-NEW-10): an SSH host key that changed, the key trusted before shown as "previously trusted".
/// The old picture shows "…" for the port and the fingerprint; a port is a number here, so it shows 22.
fn open_server_trust(s: &mut Session) -> Result<Shot, String> {
    let payload = json!({
        "kind": "ssh-host-key",
        "host": "127.0.0.1",
        "port": 22,
        "fingerprint": "…",
        "pinned": "SHA256:previously-saved-key",
    });
    open_upload_question(s, ("server-trust", payload), "s-new-10-cancel")
}

/// A manual upload window of the old pictures (S-UPL-01..03): `text` is on the clipboard, `job` opens `viewport`, which has drawn the widget
/// `ready` when this returns.
fn open_manual_upload(
    s: &mut Session,
    text: &str,
    (job, viewport, ready): (&str, &str, &str),
) -> Result<Shot, String> {
    // The clipboard holds what the old picture's state had
    sx_e2e_client::upload_suites::write_clipboard_text(&mut s.client, text)?;
    sx_e2e_client::upload_suites::job_dialog(&mut s.client, job, viewport, ready)?;
    wait_drawn(s, viewport)?;
    Ok(Shot::window(viewport))
}

/// The file-exists window of the old picture (S-PIPE-04): `shot.png` is taken, a second capture asks, and the name field holds "shot (copy)".
fn open_file_exists(s: &mut Session) -> Result<Shot, String> {
    // The old picture shows a short path; a temporary folder of the session is too long for the chip's one line, so the files go to a short one
    let folder = PathBuf::from("/tmp/sx-p04");
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    // 1. The first capture writes shot.png
    sx_e2e_client::pipeline::configure_pipeline(&mut s.client, &folder, &json!({}))?;
    sx_e2e_client::pipeline::capture_with(&mut s.client, "SaveImageToFile")?;
    // 2. The second collides and the task asks how to save
    sx_e2e_client::pipeline::configure_pipeline(
        &mut s.client,
        &folder,
        &json!({ "fileExistAction": "Ask" }),
    )?;
    sx_e2e_client::pipeline::start_capture(&mut s.client, "SaveImageToFile")?;
    wait_for_dialog(&mut s.client, "file-exists", "s-pipe-exists-cancel")?;
    // 3. The name of the old picture: focus the field, select its text, type over it
    s.client.call(
        "ui.clickId",
        json!({ "viewport": "file-exists", "id": "s-pipe-exists-name" }),
    )?;
    s.client.call(
        "ui.key",
        json!({ "viewport": "file-exists", "key": "A", "modifiers": ["command"] }),
    )?;
    s.client.call(
        "ui.text",
        json!({ "viewport": "file-exists", "text": "shot (copy)" }),
    )?;
    // 4. The old picture has no focus ring on the field: a click on the path chip takes the focus away
    s.client.call(
        "ui.clickId",
        json!({ "viewport": "file-exists", "id": "s-pipe-exists-path" }),
    )?;
    wait_drawn(s, "file-exists")?;
    Ok(Shot::window("file-exists"))
}

/// The upload confirmation of the old pictures (S-PIPE-05, S-PIPE-06): `settings` switch the warning on, `target` is uploaded with `FileUpload`.
fn open_upload_confirm(
    s: &mut Session,
    settings: &[(&str, Value)],
    target: &std::path::Path,
) -> Result<Shot, String> {
    // 1. The warning is on (the old driver's `set_setting`)
    sx_e2e_client::service_hosts::set_application(&mut s.client, settings)?;
    // 2. The upload of the file or folder stops at the question
    sx_e2e_client::upload_suites::trigger_job_on_file(&mut s.client, "FileUpload", target)?;
    wait_for_dialog(&mut s.client, "upload-confirm", "s-pipe-confirm-ok")?;
    wait_drawn(s, "upload-confirm")?;
    Ok(Shot::window("upload-confirm"))
}

/// A file of `size` bytes in the session's input folder.
fn write_input(s: &Session, name: &str, size: usize) -> Result<PathBuf, String> {
    // The folder, then the file of zeros in it
    let dir = s.personal_folder.join("e2e-input");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = dir.join(name);
    std::fs::write(&file, vec![0u8; size]).map_err(|e| e.to_string())?;
    Ok(file)
}

/// The task settings of the recorder pictures (the old driver's `REC`): the fake FFmpeg, a 200 x 120 custom region, no sound and
/// no camera. A recording ends by itself after 60 s (both pictures take about 20 s), so the fake FFmpeg never runs on for ever.
fn recorder_settings(show_bar: bool) -> serde_json::Value {
    let fake = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!(
            "../../target/fake-ffmpeg/ffmpeg{}",
            std::env::consts::EXE_SUFFIX
        ))
        .canonicalize()
        .expect("run `cargo xtask fixtures build-fake-ffmpeg` first");
    json!({ "UseDefaultAfterCaptureJob": false, "AfterCaptureJob": "SaveImageToFile", "CaptureSettings": {
        "CaptureCustomRegion": { "X": 0, "Y": 0, "Width": 200, "Height": 120 },
        "ScreenRecordShowBar": show_bar, "ScreenRecordSystemAudio": false, "ScreenRecordMicrophone": false,
        "ScreenRecordCamera": false, "ScreenRecordFixedDuration": true, "ScreenRecordDuration": 60,
        "FFmpegOptions": { "OverrideCLIPath": true, "CLIPath": fake.to_string_lossy() }
    } })
}

/// Saves the fake FFmpeg as the app's own custom program, so the device lists come from it (it lists none) and not from the
/// hardware of this Mac.
fn use_fake_ffmpeg(s: &mut Session) -> Result<(), String> {
    let options = recorder_settings(false)["CaptureSettings"]["FFmpegOptions"].clone();
    // The switch and the path the options window shows in its first card
    for key in ["OverrideCLIPath", "CLIPath"] {
        trigger_job(
            &mut s.client,
            "settings.set",
            json!({ "section": "application", "path": format!("DefaultTaskSettings.CaptureSettings.FFmpegOptions.{key}"), "value": options[key] }),
        )?;
    }
    Ok(())
}

/// The recording of the custom region, and the window of the recorder `viewport` once its element `id` is there.
fn open_recorder_window(
    s: &mut Session,
    show_bar: bool,
    (viewport, id): (&str, &str),
) -> Result<Shot, String> {
    // The device lists must come from the fake before the setup window asks for them
    use_fake_ffmpeg(s)?;
    trigger_job(
        &mut s.client,
        "recording.screen_custom_region",
        json!({ "settings": recorder_settings(show_bar) }),
    )?;
    wait_id(s, viewport, id)?;
    wait_drawn(s, viewport)?;
    Ok(Shot::window(viewport))
}

/// The FFmpeg options window with the fake FFmpeg as the custom program and no devices (the old picture's state).
fn open_ffmpeg_options(s: &mut Session) -> Result<Shot, String> {
    use_fake_ffmpeg(s)?;
    trigger_job(&mut s.client, "recording.open_options", json!({}))?;
    wait_drawn(s, "ffmpeg-options")?;
    at_size(s, Shot::window("ffmpeg-options"), (940.0, 688.0))
}

/// The FFmpeg missing prompt of the old picture (S-NEW-06): a screen recording without FFmpeg asks to download it or to choose a copy.
fn open_ffmpeg_missing(s: &mut Session) -> Result<Shot, String> {
    // The recording of a small region needs FFmpeg, which the PATH does not have
    sx_e2e_client::harness::trigger_job(
        &mut s.client,
        "recording.screen_custom_region",
        json!({ "settings": { "UseDefaultAfterCaptureJob": false, "AfterCaptureJob": "SaveImageToFile",
            "CaptureSettings": { "CaptureCustomRegion": { "X": 0, "Y": 0, "Width": 200, "Height": 120 } } } }),
    )?;
    wait_for_dialog(&mut s.client, "ffmpeg-missing", "ffmpeg-cancel")?;
    wait_drawn(s, "ffmpeg-missing")?;
    Ok(Shot::window("ffmpeg-missing"))
}

/// The message box of the old picture (S-COM-01): "Do you want to add this custom uploader?" with Yes, No and Cancel.
fn open_message_box(s: &mut Session) -> Result<Shot, String> {
    let payload = json!({
        "title": "ShareX",
        "caption": "ShareX",
        "message": "Do you want to add this custom uploader?",
        "buttons": "YesNoCancel",
        "icon": "question",
    });
    open_upload_question(s, ("message-box", payload), "s-com-01-message")
}

/// The input box of the old picture (S-COM-02): the label "Your name" over a field holding "Bob".
fn open_input_box(s: &mut Session) -> Result<Shot, String> {
    let payload = json!({ "title": "Input", "message": "Your name", "initial": "Bob" });
    open_upload_question(s, ("input-box", payload), "s-com-02-text")
}

/// The output box of the old picture (S-COM-03): two lines of text, Copy all and Close.
fn open_output_box(s: &mut Session) -> Result<Shot, String> {
    let payload = json!({ "title": "Output", "text": "https://example.com/abc000.png\nshown" });
    open_upload_question(s, ("output-box", payload), "s-com-03-text")
}

/// The select window of a custom uploader (S-DEST-06) with the options of the old picture: alpha, beta, gamma.
fn open_parser_select(s: &mut Session) -> Result<Shot, String> {
    let payload = json!({ "options": ["alpha", "beta", "gamma"] });
    open_upload_question(s, ("parser-select", payload), "s-dest-06-0")
}

/// The error window with the content of the old picture (S-COM-04): an unhandled exception with a log file and a bug report path.
fn open_error_window(s: &mut Session) -> Result<Shot, String> {
    // The hook queues the prompt through the shell, as the panic hook would
    s.client.call(
        "prompts.error",
        json!({
            "message": "Something went wrong.",
            "details": "Error: boom\n    at run (main.js:00:0)\n    at start (main.js:0:0)",
            "unhandled": true,
            "can_send_bug_report": true,
            "has_log_file": true,
        }),
    )?;
    wait_id(s, "dialog", "s-com-04-details")?;
    Ok(Shot::window("dialog"))
}

/// The actions strip with the list the old driver set for S-SHELL-09 (`[RectangleRegion, PrintScreen, None]`, `driver/states.py`).
fn open_actions_strip(s: &mut Session) -> Result<Shot, String> {
    // The list is set before the strip opens, so it is drawn with these entries and the trailing separator
    sx_e2e_client::service_hosts::set_application(
        &mut s.client,
        &[(
            "ActionsToolbarList",
            json!(["RectangleRegion", "PrintScreen", "None"]),
        )],
    )?;
    open_job(s, "ToggleActionsToolbar", "actions-toolbar")
}

/// The toolbar editor (`$TS` S-SHELL-10): the strip of `open_actions_strip`, its handle right-clicked, Edit picked (the old driver's path).
fn open_actions_editor(s: &mut Session) -> Result<Shot, String> {
    open_actions_strip(s)?;
    wait_id(s, "actions-toolbar", "s-at-handle")?;
    // The handle's menu opens on a right click at the middle of the handle
    let tree = s.client.inspect("actions-toolbar")?;
    let (x, y) = sx_e2e_client::main_window::center_of(&tree, "s-at-handle")?;
    s.client.call(
        "ui.click",
        json!({ "x": x, "y": y, "button": "right", "viewport": "actions-toolbar" }),
    )?;
    wait_id(s, "actions-toolbar", "s-at-edit")?;
    click_in(s, "actions-toolbar", "s-at-edit")?;
    wait_id(s, "actions-toolbar-editor", "s-te-list")?;
    wait_drawn(s, "actions-toolbar-editor")?;
    Ok(Shot::window("actions-toolbar-editor"))
}

/// The drop window (`$TS` S-SHELL-11): the `DragDropUpload` job opens it, idle, at its default 150 x 150 size.
fn open_drop_window(s: &mut Session) -> Result<Shot, String> {
    trigger_job(&mut s.client, "jobs.run", json!({ "job": "DragDropUpload" }))?;
    // The window is asked for through the tasks state, so it exists a moment after the job
    wait_for(Duration::from_secs(20), "the drop window", || {
        s.client
            .call("window.state", json!({ "viewport": "drop" }))
            .ok()
            .map(|_| ())
    })?;
    wait_drawn(s, "drop")?;
    Ok(Shot::window("drop"))
}

/// The effects window as `$TS` S-FX-01: a preset named Visual holding one Canvas effect, the effect selected so its options
/// show, the preview rendered, the Add menu closed.
fn open_effects_window(s: &mut Session) -> Result<Shot, String> {
    use sx_e2e_client::effects::{press, set_presets, stored_effect, wait_id, wait_preview};
    // 1. The stored preset the window opens on (the preset list is read when the window opens)
    set_presets(
        &mut s.client,
        json!([{ "Name": "Visual", "Effects": [stored_effect("Canvas")] }]),
    )?;
    // 2. The window on the built-in sample (the cube of the old picture), passed as a file so the tool's buttons show;
    //    Canvas with margin 0 keeps its 720 x 480
    let file = s.personal_folder.join("fx-cube.png");
    let sample = sx_effects::create_sample_image().map_err(|e| e.to_string())?;
    let color = image::ExtendedColorType::Rgba8;
    image::save_buffer(&file, sample.data(), sample.width(), sample.height(), color)
        .map_err(|e| e.to_string())?;
    s.client.call(
        "engine.execute",
        json!({ "id": "effects.open", "params": { "file": file.to_string_lossy() } }),
    )?;
    wait_id(&mut s.client, "s-fx-01")?;
    wait_preview(&mut s.client, "720", "480")?;
    // The old window is 1180 x 760, wider than a portrait display would open it
    resize(&mut s.client, "image-effects", 1180.0, 760.0)?;
    // 3. The Canvas row is selected, so its options are drawn beside the list
    wait_id(&mut s.client, "s-fx-effect-0")?;
    press(&mut s.client, "s-fx-effect-0")?;
    wait_drawn(s, "image-effects")?;
    Ok(Shot::window("image-effects"))
}

/// The editor on a white 400 x 300 picture at the design's window size, where the editor's dialog states start.
fn editor_picture(s: &mut Session) -> Result<(), String> {
    blank(s, 400, 300)?;
    resize(&mut s.client, "editor", 1238.0, 640.0)
}

/// `$TS` S-ED-03: Start screen > New, a 1280 x 720 solid picture; the picture is the dialog.
fn open_editor_new_image(s: &mut Session) -> Result<Shot, String> {
    // 1. The start screen, then New
    sx_e2e_client::editor::open_start(&mut s.client)?;
    resize(&mut s.client, "editor", 1238.0, 640.0)?;
    click_in(s, "editor", "editor-start-new")?;
    wait_id(s, "editor", "s-ed-03")?;
    // 2. The size and the solid background of the old picture
    fill_number(&mut s.client, "editor-new-width", "1280")?;
    fill_number(&mut s.client, "editor-new-height", "720")?;
    click_in(s, "editor", "editor-new-solid")?;
    wait_drawn(s, "editor")?;
    Ok(Shot::element("editor", "s-ed-03"))
}

/// `$TS` S-ED-04: File > Exit on a changed picture; the picture is the confirmation.
fn open_editor_exit_confirmation(s: &mut Session) -> Result<Shot, String> {
    // 1. One rectangle makes the picture changed, so Exit asks first
    editor_picture(s)?;
    select_tool(&mut s.client, "Rectangle")?;
    drag_image(&mut s.client, (60.0, 60.0), (220.0, 180.0))?;
    // 2. File > Exit
    click_in(s, "editor", "tb-File")?;
    wait_id(s, "editor", "file-exit")?;
    click_in(s, "editor", "file-exit")?;
    wait_id(s, "editor", "s-ed-04")?;
    wait_drawn(s, "editor")?;
    Ok(Shot::element("editor", "s-ed-04"))
}

/// `$TS` S-ED-05: the Image tool picks a 100 x 50 file; the picture is the insert dialog.
fn open_editor_insert_dialog(s: &mut Session) -> Result<Shot, String> {
    // 1. The file the fake open dialog answers with
    editor_picture(s)?;
    let incoming = s.personal_folder.join("visual-inputs").join("incoming.png");
    write_png(&incoming, 100, 50, [128, 128, 128, 255])?;
    select_tool(&mut s.client, "Image")?;
    answer_dialog(&mut s.client, "open", Some(&incoming))?;
    // 2. A click on the picture asks for the file, then how to place it
    click_image(&mut s.client, (50.0, 50.0))?;
    wait_id(s, "editor", "s-ed-05")?;
    wait_drawn(s, "editor")?;
    Ok(Shot::element("editor", "s-ed-05"))
}

/// `$TS` S-ED-06: the Emoji tool's picker in its browse state.
fn open_editor_emoji_picker(s: &mut Session) -> Result<Shot, String> {
    editor_picture(s)?;
    // The Emoji tool opens its picker on a click in the picture
    select_tool(&mut s.client, "Emoji")?;
    click_image(&mut s.client, (20.0, 20.0))?;
    wait_id(s, "editor", "s-ed-06")?;
    wait_drawn(s, "editor")?;
    Ok(Shot::element("editor", "s-ed-06"))
}

/// `$TS` S-ED-07: the effects browser panel.
fn open_editor_effects_panel(s: &mut Session) -> Result<Shot, String> {
    editor_picture(s)?;
    // The toolbar button opens the effects sidebar
    click_in(s, "editor", "tb-ImageEffects")?;
    wait_id(s, "editor", "s-ed-07")?;
    wait_drawn(s, "editor")?;
    Ok(Shot::element("editor", "s-ed-07"))
}

/// `$TS` S-ED-08: Customize toolbar; the picture is the dialog.
fn open_editor_customize(s: &mut Session) -> Result<Shot, String> {
    editor_picture(s)?;
    // The editor core opens the dialog that customizes the toolbar
    sx_e2e_client::editor::core(&mut s.client, json!({ "op": "customize" }))?;
    wait_id(s, "editor", "s-ed-08")?;
    wait_drawn(s, "editor")?;
    Ok(Shot::element("editor", "s-ed-08"))
}

/// `$TS` S-FX-02: the packager dialog over the effects window of S-FX-01.
fn open_effects_packager(s: &mut Session) -> Result<Shot, String> {
    open_effects_window(s)?;
    // The footer button opens the packager over the window
    sx_e2e_client::effects::press(&mut s.client, "s-fx-package")?;
    wait_id(s, "image-effects", "s-fx-02")?;
    // The old picture shows the two paths shortened to the effects folder; the run's own temporary folder would put other text there
    let fill = sx_e2e_client::editor::fill;
    fill(
        &mut s.client,
        "image-effects",
        "s-fx-pack-assets",
        "…/ImageEffects/Visual",
    )?;
    fill(
        &mut s.client,
        "image-effects",
        "s-fx-pack-output",
        "…/ImageEffects/Visual.sxie",
    )?;
    // A click on the card's empty head takes the focus ring off the second field
    sx_e2e_client::effects::press(&mut s.client, "s-fx-02")?;
    wait_drawn(s, "image-effects")?;
    Ok(Shot::element("image-effects", "s-fx-02"))
}

/// `$TS` S-FX-03: the confirmation to clear the effects of S-FX-01's preset.
fn open_effects_clear_confirmation(s: &mut Session) -> Result<Shot, String> {
    open_effects_window(s)?;
    // Clearing the effects asks first
    sx_e2e_client::effects::press(&mut s.client, "s-fx-effect-clear")?;
    wait_id(s, "image-effects", "s-fx-03")?;
    wait_drawn(s, "image-effects")?;
    Ok(Shot::element("image-effects", "s-fx-03"))
}

/// `$TS` S-COM-07: a 120 x 80 grey picture in the editor, then the Print button: the print options.
fn open_print_options(s: &mut Session) -> Result<Shot, String> {
    let file = s.personal_folder.join("visual-inputs").join("print.png");
    write_png(&file, 120, 80, [128, 128, 128, 255])?;
    // A picture on the editor is what the Print button of its bottom bar prints
    sx_e2e_client::editor::open_file(s, &file, 120, 80)?;
    resize(&mut s.client, "editor", 1238.0, 640.0)?;
    click_in(s, "editor", "bb-print")?;
    wait_drawn(s, "print-options")?;
    Ok(Shot::window("print-options"))
}

/// A grey 200 x 100 picture pinned from the clipboard, as the pin states start.
fn pinned_picture(s: &mut Session) -> Result<(), String> {
    put_clipboard_image(s, 200, 100)?;
    trigger_job(&mut s.client, "pin.from_clipboard", json!({}))?;
    sx_e2e_client::pin::wait_new_pin(&mut s.client, 0).map(|_| ())
}

/// `$TS` S-PIN-02: the pinned window at rest.
fn open_pinned_window(s: &mut Session) -> Result<Shot, String> {
    pinned_picture(s)?;
    wait_drawn(s, "pin")?;
    Ok(Shot::window("pin"))
}

/// `$TS` S-PIN-03: the options opened from the pinned window's hover toolbar.
fn open_pin_options(s: &mut Session) -> Result<Shot, String> {
    pinned_picture(s)?;
    // The toolbar shows while the pointer is over the pin
    sx_e2e_client::pin::hover(&mut s.client, sx_e2e_client::pin::centre(224, 124))?;
    wait_id(s, "pin", "pin-options")?;
    click_in(s, "pin", "pin-options")?;
    wait_drawn(s, "pin-options")?;
    Ok(Shot::window("pin-options"))
}

/// The editor opened without a picture (`$TS` S-ED-02): the start screen; the picture is the card `s-ed-02`.
fn open_editor_start_screen(s: &mut Session) -> Result<Shot, String> {
    // 1. The editor opens on its start screen and the entries are drawn
    sx_e2e_client::editor::open_start(&mut s.client)?;
    // 2. The card itself is drawn (it is placed on the second frame)
    wait_id(s, "editor", "s-ed-02")?;
    wait_drawn(s, "editor")?;
    Ok(Shot::element("editor", "s-ed-02"))
}

/// The editor's Alpha effect dialog (`$TS` S-ED-07a): the effects browser, the Alpha row, the dialog; the picture is the dialog.
fn open_editor_alpha_dialog(s: &mut Session) -> Result<Shot, String> {
    // 1. A white 400 x 300 picture in an editor of the design's size
    blank(s, 400, 300)?;
    resize(&mut s.client, "editor", 1238.0, 640.0)?;
    // 2. The effects browser, then the Alpha row (the first row with a parameter dialog in `$TS`)
    click_in(s, "editor", "tb-ImageEffects")?;
    wait_id(s, "editor", "fx-item-adjustments-alpha")?;
    click_in(s, "editor", "fx-item-adjustments-alpha")?;
    // 3. The dialog is open and drawn
    wait_id(s, "editor", "s-ed-07-dialog")?;
    wait_drawn(s, "editor")?;
    Ok(Shot::element("editor", "s-ed-07-dialog"))
}

/// A folder as an existing ShareX leaves it: the two documents the import wizard reads (`$TS` `import-wizard.test.ts`).
fn import_source(s: &Session) -> Result<PathBuf, String> {
    let dir = s.personal_folder.join("orig-sharex").join("ShareX");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    // The application document only names its version
    std::fs::write(
        dir.join("ApplicationConfig.json"),
        json!({ "ApplicationVersion": "17.0.0" }).to_string(),
    )
    .map_err(|e| e.to_string())?;
    // The uploaders document has one destination with a token and one custom uploader
    let uploaders = json!({
        "ImgurOAuth2Info": {
            "Client_ID": "orig-client", "Client_Secret": "",
            "Token": { "access_token": "imported-access", "refresh_token": "imported-refresh", "expires_in": 3600, "token_type": "bearer" },
        },
        "CustomUploadersList": [{
            "Version": "17.0.0", "Name": "Imported host", "DestinationType": "ImageUploader", "RequestMethod": "POST",
            "RequestURL": "https://imported.example.com/up", "Body": "MultipartFormData", "FileFormName": "file",
        }],
    });
    std::fs::write(dir.join("UploadersConfig.json"), uploaders.to_string()).map_err(|e| e.to_string())?;
    Ok(dir)
}

/// The import wizard on its second step, "What to import", over the folder of `import_source` (`$TS` S-NEW-03).
fn open_import_items(s: &mut Session) -> Result<(), String> {
    let source = import_source(s)?;
    // 1. Application settings > Settings > Import from an existing ShareX
    open_application_page(s, "settings")?;
    click_in(s, "settings", "s-control-importexisting")?;
    wait_id(s, "import-wizard", "s-import-browse")?;
    // 2. The folder dialog answers with the source, Browse reads it, Next shows the items
    sx_e2e_client::editor::answer_dialog(&mut s.client, "folder", Some(&source))?;
    click_in(s, "import-wizard", "s-import-browse")?;
    // The folder is read off the UI thread
    std::thread::sleep(Duration::from_millis(1500));
    click_in(s, "import-wizard", "s-import-next")?;
    wait_id(s, "import-wizard", "s-import-item-settings")
}

/// The wizard's items step (`$TS` S-NEW-03).
fn open_import_wizard(s: &mut Session) -> Result<Shot, String> {
    open_import_items(s)?;
    wait_drawn(s, "import-wizard")?;
    Ok(Shot::window("import-wizard"))
}

/// The import report after only the destinations and custom uploaders were imported (`$TS` S-NEW-04).
fn open_import_report(s: &mut Session) -> Result<Shot, String> {
    open_import_items(s)?;
    // Only destinations and custom uploaders stay ticked
    for item in ["settings", "history", "workflows", "imageeffects"] {
        click_in(s, "import-wizard", &format!("s-import-item-{item}"))?;
    }
    click_in(s, "import-wizard", "s-import-run")?;
    wait_drawn(s, "import-report")?;
    Ok(Shot::window("import-report"))
}

/// The directory indexer window (`$TS` Tools > Index folder).
fn open_directory_indexer(s: &mut Session) -> Result<Shot, String> {
    trigger_job(&mut s.client, "tools.indexer.open", json!({}))?;
    wait_drawn(s, "directory-indexer")?;
    Ok(Shot::window("directory-indexer"))
}

/// The tool window of `job` at the size its old picture was taken at: wider than the screen, or smaller than the display.
fn open_job_at(s: &mut Session, job: &str, viewport: &str, size: (f64, f64)) -> Result<Shot, String> {
    let shot = open_job(s, job, viewport)?;
    at_size(s, shot, size)
}

/// A blue 80 x 40 picture named `name` in the personal folder (the input of the old pictures of OCR and Analyze image).
fn blue_picture(s: &Session, name: &str) -> Result<PathBuf, String> {
    let file = s.personal_folder.join(name);
    sx_e2e_client::editor::write_png(&file, 80, 40, [40, 120, 220, 255])?;
    Ok(file)
}

/// The permission onboarding (`$TS` S-NEW-01) under the answers the old picture shows (`Launch::Permissions`): the refresh finds
/// Screen Recording refused, so the window asks to be shown. The app does not refresh at start-up yet (R5-15), so the test asks.
fn open_onboarding(s: &mut Session) -> Result<Shot, String> {
    trigger_job(
        &mut s.client,
        "permissions.refresh",
        json!({ "os": "macos", "onboardingDone": false }),
    )?;
    wait_drawn(s, "onboarding")?;
    Ok(Shot::window("onboarding"))
}

/// The OCR language manager (`$TS` S-NEW-09): the OCR window on a picture, then *Manage languages…*, as the old driver did.
fn open_ocr_packs(s: &mut Session) -> Result<Shot, String> {
    // Open the OCR window on a picture, press Manage languages…, then wait for the manager's window
    let file = blue_picture(s, "ocr.png")?;
    trigger_job(
        &mut s.client,
        "ocr.start",
        json!({ "file": file.to_string_lossy() }),
    )?;
    wait_for(Duration::from_secs(20), "the Manage languages button", || {
        let tree = s.client.inspect("ocr").ok()?;
        sx_e2e_client::main_window::node_in(&tree, "s-ocr-manage-languages").map(|_| ())
    })?;
    sx_e2e_client::editor::click(&mut s.client, "ocr", "s-ocr-manage-languages")?;
    wait_drawn(s, "ocr-packs")?;
    Ok(Shot::window("ocr-packs"))
}

/// The OCR window after a refused language pack (`$TS` S-TOOL-10). macOS reads English with no pack (ADR 0014), so the pack
/// refused here is Hebrew's, one of the languages Vision does not list: the same window state with another language name.
fn open_ocr(s: &mut Session) -> Result<Shot, String> {
    let file = blue_picture(s, "ocr.png")?;
    // The mock host answers the pack download with bytes that are not the pack
    s.server.reply(
        "GET /__host/github.com/tesseract-ocr/tessdata_fast/raw/main/heb.traineddata",
        sx_e2e_client::mock_http::MockReply {
            body: b"not a traineddata file".to_vec(),
            ..Default::default()
        },
    );
    let language = json!({ "captureSettings": { "ocrOptions": { "language": "he" } } });
    trigger_job(
        &mut s.client,
        "ocr.start",
        json!({ "file": file.to_string_lossy(), "taskSettings": language }),
    )?;
    // The picture is taken once the refusal is on screen
    wait_for(Duration::from_secs(20), "the OCR error", || {
        let tree = s.client.inspect("ocr").ok()?;
        sx_e2e_client::main_window::node_in(&tree, "s-ocr-error").map(|_| ())
    })?;
    wait_drawn(s, "ocr")?;
    Ok(Shot::window("ocr"))
}

/// The Analyze image window on the blue picture, with no API key configured (`$TS` S-TOOL-13).
fn open_analyze_image(s: &mut Session) -> Result<Shot, String> {
    let file = blue_picture(s, "analyze.png")?;
    trigger_job(
        &mut s.client,
        "jobs.run",
        json!({ "job": "AnalyzeImage", "file": file.to_string_lossy() }),
    )?;
    wait_drawn(s, "analyze-image")?;
    Ok(Shot::window("analyze-image"))
}

/// A tool window that the tray's Tools menu opens (no hotkey job).
fn open_tray_tool(s: &mut Session, tool: &str, viewport: &str) -> Result<Shot, String> {
    s.client
        .call("tray.pick", json!({ "id": format!("tool:{tool}") }))?;
    wait_drawn(s, viewport)?;
    Ok(Shot::window(viewport))
}

/// The clipboard viewer on the text the old picture shows.
fn open_clipboard_viewer(s: &mut Session) -> Result<Shot, String> {
    s.client.call(
        "platform.fake.clipboard.write",
        json!({ "text": "clipboard viewer text" }),
    )?;
    open_job(s, "ClipboardViewer", "clipboard-viewer")
}

/// The monitor test's control panel: the old picture is the panel alone (the window itself fills the screen).
fn open_monitor_test(s: &mut Session) -> Result<Shot, String> {
    trigger_job(&mut s.client, "jobs.run", json!({ "job": "MonitorTest" }))?;
    wait_drawn(s, "monitor-test")?;
    Ok(Shot::element("monitor-test", "mt-panel"))
}

/// The destination settings window on one page (`$TS` `nav-imgur`).
fn open_destination_page(s: &mut Session, page: &str) -> Result<Shot, String> {
    sx_e2e_client::destinations::open_page(&mut s.client, page)?;
    wait_drawn(s, sx_e2e_client::destinations::VIEWPORT)?;
    Ok(Shot::window(sx_e2e_client::destinations::VIEWPORT))
}

/// The browser sign-in waiting window of Google Drive (`$TS` S-DEST-02): the owner's own registration, the account card's Connect.
/// The e2e app stubs the browser, so nothing opens on the machine.
fn open_oauth_listener(s: &mut Session) -> Result<Shot, String> {
    use sx_e2e_client::destinations::{VIEWPORT, open_page, patch_uploaders};
    // 1. A client id is all the flow needs
    patch_uploaders(
        &mut s.client,
        &json!({ "GoogleDriveOAuth2Info": { "Client_ID": "e2e-client", "Client_Secret": "e2e-secret" } }),
    )?;
    open_page(&mut s.client, "googledrive")?;
    // 2. Connect: no settle after it, a waiting sign-in keeps the app busy
    s.client.call(
        "ui.clickId",
        json!({ "id": "s-dest-account-connect-googledrive-googledriveoauth2info", "viewport": VIEWPORT }),
    )?;
    wait_drawn(s, "oauth-listener")?;
    Ok(Shot::window("oauth-listener"))
}

/// The remote storage browser on a real SFTP server whose folder `up` holds the folder `old` and the empty file `b.png`
/// (`$TS` S-DEST-07): the FTP page's Browse.
fn open_remote_listing(s: &mut Session) -> Result<Shot, String> {
    use sx_e2e_client::destinations::{VIEWPORT, open_page, patch_uploaders};
    // 1. The folder the account shows, with its two entries
    let up = s.personal_folder.join("rs-cov").join("up");
    std::fs::create_dir_all(up.join("old")).map_err(|e| e.to_string())?;
    std::fs::write(up.join("b.png"), b"").map_err(|e| e.to_string())?;
    // 2. The server, kept up for the pictures, and the account that knows its key
    let server = sx_e2e_client::sftp_host::SftpHost::start(&s.personal_folder.join("sshd"))?;
    patch_uploaders(
        &mut s.client,
        &json!({ "FTPAccountList": [server.account(&up, Some(&server.fingerprint))], "FTPSelectedImage": 0 }),
    )?;
    SFTP_HOSTS.lock().unwrap_or_else(|e| e.into_inner()).push(server);
    // 3. Browse on the FTP page
    open_page(&mut s.client, "ftp")?;
    click_in(s, VIEWPORT, "s-dest-control-ftp-browser")?;
    // 4. The listing is drawn: the folder row and the file row
    wait_id(s, "remote-storage", "s-rs-row-1")?;
    wait_drawn(s, "remote-storage")?;
    Ok(Shot::window("remote-storage"))
}

/// The link the mock host answers for the response window: the text the old picture shows (`$TS`
/// `visual-destinations.test.ts` masks the address's digits).
const RESPONSE_LINK: &str = "http://000.0.0.0/up/shot.png";

/// The response window of a finished custom-uploader task (`$TS` S-DEST-05): a file is uploaded to the mock host, and the task's
/// Show response command opens the window.
fn open_response_window(s: &mut Session) -> Result<Shot, String> {
    // 1. The mock host is every destination (the custom uploader answers pictures, files and text)
    pipeline_defaults(s)?;
    let link = json!({ "link": RESPONSE_LINK }).to_string();
    s.server
        .reply("POST /upload", sx_e2e_client::service_hosts::body_reply(&link));
    // 2. One file upload, finished when the queue is idle
    let file = sx_e2e_client::service_hosts::write_input_file(&s.personal_folder)?;
    trigger_job(
        &mut s.client,
        "jobs.run",
        json!({ "job": "FileUpload", "file": file }),
    )?;
    when_idle(&mut s.client)?;
    // 3. The finished task's response window
    let tasks = sx_e2e_client::main_window::tasks_of(&mut s.client)?;
    let task = tasks.last().ok_or("no task finished")?;
    trigger_job(
        &mut s.client,
        "tasks.show_response",
        json!({ "task": task["id"] }),
    )?;
    wait_drawn(s, "response")?;
    Ok(Shot::window("response"))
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

/// The quick task editor (`$TS` S-SHELL-13): the settings' command opens it; the old picture is the window forced to 1000 x 700.
fn open_quick_task_editor(s: &mut Session) -> Result<Shot, String> {
    // 1. The command the settings page's "Edit quick task menu" button gives
    trigger_job(&mut s.client, "quick_tasks.open_editor", json!({}))?;
    wait_for_dialog(&mut s.client, "quick-task-editor", "s-qt-list")?;
    wait_drawn(s, "quick-task-editor")?;
    // 2. The old driver resized the window before the shot
    at_size(s, Shot::window("quick-task-editor"), (1000.0, 700.0))
}

/// The quick task menu (`$TS` S-SHELL-12): a full-screen capture with the menu flag, which stops at the question.
fn open_quick_task_menu(s: &mut Session) -> Result<Shot, String> {
    // 1. The mock host is every destination (the presets are the defaults)
    pipeline_defaults(s)?;
    // 2. One capture with only the menu flag; the task waits for the answer
    with_flags(s, "ShowQuickTaskMenu", "None")?;
    trigger_hotkey_job(&mut s.client, "PrintScreen")?;
    wait_for_dialog(&mut s.client, "quick-task-menu", "s-pipe-quick-continue")?;
    wait_drawn(s, "quick-task-menu")?;
    Ok(Shot::window("quick-task-menu"))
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
    (s_shell_01a, "s-shell-01a", Mock, open_main_with_two_tiles),
    (s_shell_02, "s-shell-02", Plain, open_main_rail),
    (s_shell_03, "s-shell-03", Plain, open_tools_flyout),
    (s_shell_05, "s-shell-05", StartScreen, open_start_screen),
    (s_shell_06, "s-shell-06", UpToDate, open_about),
    (s_shell_07, "s-shell-07", Plain, open_debug_log),
    (s_shell_08, "s-shell-08", Plain, open_toast),
    (s_com_10, "s-com-10", Plain, open_toast),
    (s_com_01, "s-com-01", Plain, open_message_box),
    (s_com_02, "s-com-02", Plain, open_input_box),
    (s_com_03, "s-com-03", Plain, open_output_box),
    (s_com_04, "s-com-04", Plain, open_error_window),
    (s_new_10, "s-new-10", Plain, open_server_trust),
    (s_dest_03, "s-dest-03", Plain, open_email_window),
    (s_dest_04, "s-dest-04", Plain, open_youtube_window),
    (s_dest_06, "s-dest-06", Plain, open_parser_select),
    (s_com_05, "s-com-05", Plain, open_select_dialog),
    (s_com_08, "s-com-08", Update, open_update_question),
    (s_shell_09, "s-shell-09", Plain, open_actions_strip),
    (s_shell_10, "s-shell-10", Plain, open_actions_editor),
    (s_shell_11, "s-shell-11", Plain, open_drop_window),
    (s_shell_12, "s-shell-12", Mock, open_quick_task_menu),
    (s_shell_13, "s-shell-13", Plain, open_quick_task_editor),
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
    (s_set_02, "s-set-02", Plain, |s| open_workflow_task_page(s, "task")),
    (s_set_02_actions, "s-set-02-actions", Plain, |s| open_workflow_task_page(s, "actions")),
    (s_set_02_advanced, "s-set-02-advanced", Plain, |s| open_workflow_task_page(s, "advanced")),
    (s_set_02_capture_ocr, "s-set-02-capture-ocr", Plain, |s| open_workflow_task_page(s, "capture-ocr")),
    (s_set_02_capture_region, "s-set-02-capture-region", Plain, |s| open_workflow_task_page(s, "capture-region")),
    (s_set_02_capture_screen_recorder, "s-set-02-capture-screen-recorder", Plain, |s| open_workflow_task_page(s, "capture-screen-recorder")),
    (s_set_02_capture, "s-set-02-capture", Plain, |s| open_workflow_task_page(s, "capture")),
    (s_set_02_general_notifications, "s-set-02-general-notifications", Plain, |s| open_workflow_task_page(s, "general-notifications")),
    (s_set_02_general, "s-set-02-general", Plain, |s| open_workflow_task_page(s, "general")),
    (s_set_02_image_effects, "s-set-02-image-effects", Plain, |s| open_workflow_task_page(s, "image-effects")),
    (s_set_02_image_thumbnail, "s-set-02-image-thumbnail", Plain, |s| open_workflow_task_page(s, "image-thumbnail")),
    (s_set_02_image, "s-set-02-image", Plain, |s| open_workflow_task_page(s, "image")),
    (s_set_02_tools_image_editor, "s-set-02-tools-image-editor", Plain, |s| open_workflow_task_page(s, "tools-image-editor")),
    (s_set_02_tools_mouse_highlighter, "s-set-02-tools-mouse-highlighter", Plain, |s| open_workflow_task_page(s, "tools-mouse-highlighter")),
    (s_set_02_tools, "s-set-02-tools", Plain, |s| open_workflow_task_page(s, "tools")),
    (s_set_02_upload_clipboard, "s-set-02-upload-clipboard", Plain, |s| open_workflow_task_page(s, "upload-clipboard")),
    (s_set_02_upload_file_naming, "s-set-02-upload-file-naming", Plain, |s| open_workflow_task_page(s, "upload-file-naming")),
    (s_set_02_upload_filters, "s-set-02-upload-filters", Plain, |s| open_workflow_task_page(s, "upload-filters")),
    (s_set_02_upload, "s-set-02-upload", Plain, |s| open_workflow_task_page(s, "upload")),
    (s_set_02_watch_folders, "s-set-02-watch-folders", Plain, |s| open_workflow_task_page(s, "watch-folders")),
    (s_set_02_defaults, "s-set-02-defaults", Plain, open_default_task_page),
    (s_set_01a, "s-set-01a", Plain, open_format_card),
    (s_set_03, "s-set-03", Plain, open_hotkey_settings),
    (s_new_02, "s-new-02", Permissions, open_checklist_card),
    (s_set_02a, "s-set-02a", Plain, |s| open_task_overlay(s, "t-actions", ("s-program-add", "s-sset02a"))),
    (s_set_02b, "s-set-02b", Plain, |s| open_task_overlay(s, "t-watch-folders", ("s-watch-add", "s-sset02b"))),
    (s_set_02c, "s-set-02c", Plain, |s| open_task_overlay(s, "t-general-notifications", ("s-toast-buttons-configure", "s-sset02c"))),
    (s_set_02d, "s-set-02d", Plain, |s| open_task_overlay(s, "t-tools-image-editor", ("s-control-ttoolbaritems", "s-ed-08"))),
    (s_dest_01, "s-dest-01", Mock, |s| {
        let shot = open_destination_page(s, "imgur")?;
        // The old picture is 1000 x 700 (the `$TS` default is 1100 x 760)
        at_size(s, shot, (1000.0, 700.0))
    }),
    (s_dest_02, "s-dest-02", Plain, open_oauth_listener),
    (s_dest_07, "s-dest-07", Plain, open_remote_listing),
    (s_dest_05, "s-dest-05", Mock, open_response_window),
    (s_fx_01, "s-fx-01", Plain, open_effects_window),
    (s_ed_02, "s-ed-02", Plain, open_editor_start_screen),
    (s_ed_07a, "s-ed-07a", Mock, open_editor_alpha_dialog),
    (s_ed_03, "s-ed-03", Plain, open_editor_new_image),
    (s_ed_04, "s-ed-04", Mock, open_editor_exit_confirmation),
    (s_ed_05, "s-ed-05", Mock, open_editor_insert_dialog),
    (s_ed_06, "s-ed-06", Mock, open_editor_emoji_picker),
    (s_ed_07, "s-ed-07", Mock, open_editor_effects_panel),
    (s_ed_08, "s-ed-08", Mock, open_editor_customize),
    (s_fx_02, "s-fx-02", Plain, open_effects_packager),
    (s_fx_03, "s-fx-03", Plain, open_effects_clear_confirmation),
    (s_com_07, "s-com-07", Mock, open_print_options),
    (s_pin_02, "s-pin-02", Mock, open_pinned_window),
    (s_pin_03, "s-pin-03", Mock, open_pin_options),
    (s_new_01, "s-new-01", Permissions, open_onboarding),
    (s_new_09, "s-new-09", Mock, open_ocr_packs),
    (s_new_03, "s-new-03", Plain, |s| {
        let shot = open_import_wizard(s)?;
        // The old picture is the 560 x 464 card of the wizard (`$TS` shows it inside the settings window)
        at_size(s, shot, (560.0, 464.0))
    }),
    (s_new_04, "s-new-04", Plain, |s| {
        let shot = open_import_report(s)?;
        // The old picture is the 560 x 648 card of the report
        at_size(s, shot, (560.0, 648.0))
    }),
    (s_tool_21, "s-tool-21", Plain, open_directory_indexer),
    (s_cap_01, "s-cap-01", Overlay, open_region_overlay),
    (s_cap_02, "s-cap-02", Picker, open_screen_picker),
    (s_pipe_01, "s-pipe-01", Mock, |s| open_capture_dialog(s, ("SaveImageToFile, ShowAfterCaptureWindow", "CopyURLToClipboard"), "after-capture", "s-pipe-after-continue")),
    (s_pipe_02, "s-pipe-02", Mock, |s| open_capture_dialog(s, ("SaveImageToFile, UploadImageToHost, ShowBeforeUploadWindow", "CopyURLToClipboard"), "before-upload", "s-pipe-before-upload")),
    (s_pipe_03, "s-pipe-03", Mock, open_after_upload),
    (s_tool_02, "s-tool-02", Plain, |s| open_job(s, "ImageSplitter", "image-splitter")),
    (s_tool_03, "s-tool-03", Plain, |s| open_job_at(s, "ImageResizer", "image-resizer", (1180.0, 650.0))),
    (s_tool_04, "s-tool-04", Plain, |s| open_job_at(s, "ImageConverter", "image-converter", (1180.0, 740.0))),
    (s_tool_05, "s-tool-05", Plain, |s| open_job_at(s, "ImageWatermark", "image-watermark", (1220.0, 930.0))),
    (s_tool_06, "s-tool-06", Plain, |s| open_job(s, "ImageThumbnailer", "image-thumbnailer")),
    (s_tool_07, "s-tool-07", Plain, |s| open_job_at(s, "ImageComparer", "image-comparer", (1180.0, 760.0))),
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
    (s_new_06, "s-new-06", NoFfmpeg, open_ffmpeg_missing),
    (s_pipe_04, "s-pipe-04", Mock, open_file_exists),
    (s_pipe_05, "s-pipe-05", Mock, |s| {
        // The old driver's 1.5 MB file with the large-file warning on
        let file = write_input(s, "big.bin", 1_500_000)?;
        open_upload_confirm(s, &[("ShowLargeFileSizeWarning", json!(1))], &file)
    }),
    (s_pipe_06, "s-pipe-06", Mock, |s| {
        // The old driver's folder of 11 small files with the multi-upload warning on
        let dir = s.personal_folder.join("e2e-input").join("many");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        for i in 0..11 {
            std::fs::write(dir.join(format!("f{i}.txt")), "x".repeat(10 + i)).map_err(|e| e.to_string())?;
        }
        open_upload_confirm(s, &[("ShowMultiUploadWarning", json!(true))], &dir)
    }),
    (s_upl_01, "s-upl-01", Mock, |s| {
        open_manual_upload(s, "hello clipboard", ("ClipboardUploadWithContentViewer", "clipboard-upload", "s-upl-clipboard-upload"))
    }),
    (s_upl_02, "s-upl-02", Mock, |s| {
        open_manual_upload(s, "https://example.com/picture.png", ("UploadURL", "url-upload", "s-upl-url-input"))
    }),
    (s_upl_03, "s-upl-03", Mock, |s| {
        open_manual_upload(s, "https://example.com/a/very/long/url", ("ShortenURL", "url-upload", "s-upl-url-input"))
    }),
    (s_com_06, "s-com-06", Plain, |s| open_job(s, "ColorPicker", "color-picker")),
    (s_pin_01, "s-pin-01", Plain, |s| open_job(s, "PinToScreen", "pin-startup")),
    (s_cap_03, "s-cap-03", Plain, |s| {
        // The window at rest, never run: the job would start a capture at once (the old test used the hook `openWindow`)
        s.client.call("app.openWindow", json!({ "kind": "scrolling-capture" }))?;
        wait_drawn(s, "scrolling-capture")?;
        // The old picture is 900 x 618 (the `$TS` default is 900 x 650)
        at_size(s, Shot::window("scrolling-capture"), (900.0, 618.0))
    }),
    (s_cap_04, "s-cap-04", Scrolling, open_scroll_border),
    (s_view_01, "s-view-01", Plain, open_viewer_on_a_grey_picture),
    (s_rec_01, "s-rec-01", Mock, |s| open_recorder_window(s, false, ("recorder-bar", "rec-handle"))),
    (s_rec_02, "s-rec-02", Mock, |s| open_recorder_window(s, true, ("recorder-setup", "rec-setup-record"))),
    (s_rec_03, "s-rec-03", Mock, open_ffmpeg_options),
    (s_cap_05, "s-cap-05", Plain, |s| {
        let shot = open_job(s, "AutoCapture", "auto-capture")?;
        // The old picture is 460 x 498 (the `$TS` default is 460 x 530)
        at_size(s, shot, (460.0, 498.0))
    }),
    (s_tool_24, "s-tool-24", Single, |s| open_job_at(s, "Ruler", "ruler", (320.0, 200.0))),
    (s_tool_10, "s-tool-10", Mock, open_ocr),
    (s_tool_13, "s-tool-13", Plain, open_analyze_image),
    (s_tool_14, "s-tool-14", Plain, |s| open_job(s, "VideoConverter", "video-converter")),
    (s_tool_15, "s-tool-15", Plain, |s| open_job(s, "VideoTrimmer", "video-trimmer")),
    (s_tool_16, "s-tool-16", Plain, |s| open_job(s, "VideoThumbnailer", "video-thumbnailer")),
    (s_tool_17, "s-tool-17", Plain, |s| open_tray_tool(s, "VideoPlayer", "video-player")),
    (s_tool_18, "s-tool-18", Plain, |s| {
        let shot = open_tray_tool(s, "AnimatedGifMaker", "gif-maker")?;
        at_size(s, shot, (1120.0, 650.0))
    }),
    (s_tool_22, "s-tool-22", Windows, |s| open_job(s, "BorderlessWindow", "borderless-window")),
    (s_tool_23, "s-tool-23", Windows, |s| open_job(s, "InspectWindow", "inspect-window")),
    (s_tool_26, "s-tool-26", Plain, open_clipboard_viewer),
    (s_tool_27, "s-tool-27", Plain, open_monitor_test),
    (s_cu_01, "s-cu-01", Mock, |s| {
        let shot = open_mock_host(s, "tab-request")?;
        // The old picture is 1000 x 700 (the `$TS` default is 1120 x 760)
        at_size(s, shot, (1000.0, 700.0))
    }),
    (s_cu_01a, "s-cu-01a", Mock, open_url_syntax_test),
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

/// The node `id` of a tree, if the window draws it.
fn find_node<'a>(tree: &'a Value, id: &str) -> Option<&'a Value> {
    tree["nodes"].as_array()?.iter().find(|n| n["id"] == id)
}

/// Covers: [UI-P-3-01] The Task settings of a workflow open as the old picture's window: the window is the workflow's own (it
/// has the `Task` row `t-task`, which the Default task settings window has not), its first page is the Task page (the job
/// chooser `s-control-tjob`), and a click on another row moves off the Task page.
#[test]
fn ui_p_3_01_the_workflow_task_window_opens_on_its_task_page() {
    // Each page on its own app launch, as the suite's states are
    for page in ["task", "general", "upload", "tools"] {
        let mut s = Session::start(&options(Launch::Plain)).expect("the app starts");
        when_idle(&mut s.client).expect("the app is idle");
        let opened = open_workflow_task_page(&mut s, page);
        let tree = s.client.inspect("task-settings");
        s.close();
        opened.unwrap_or_else(|e| panic!("{page}: the window did not open: {e}"));
        let tree = tree.expect("the task settings tree");
        // The workflow's own window has the Task row
        assert!(
            find_node(&tree, "t-task").is_some(),
            "{page}: no `t-task` row: this is the Default window"
        );
        // The job chooser is on the Task page only
        assert_eq!(
            find_node(&tree, "s-control-tjob").is_some(),
            page == "task",
            "{page}: the Task page's job chooser"
        );
    }
}

/// Covers: [UI-P-3-02] The actions strip opens with the two entries of the old picture (Rectangle region, Print screen) and
/// nothing else, and the tip toast opens as the window `toast` with its root `s-shell-08` (the text is checked on the picture).
#[test]
fn ui_p_3_02_the_strip_has_two_entries_and_the_toast_is_open() {
    let mut s = Session::start(&options(Launch::Plain)).expect("the app starts");
    when_idle(&mut s.client).expect("the app is idle");
    open_actions_strip(&mut s).expect("the strip opens");
    let strip = s.client.inspect("actions-toolbar").expect("the strip tree");
    open_toast(&mut s).expect("the toast opens");
    let toast = s.client.inspect("toast").expect("the toast tree");
    s.close();
    // The strip's job buttons, left to right as drawn (the accessibility tree does not list them in that order)
    let mut placed: Vec<(f64, &str)> = strip["nodes"]
        .as_array()
        .expect("nodes")
        .iter()
        .filter_map(|n| Some((n["bounds"][0].as_f64()?, n["id"].as_str()?)))
        .filter(|(_, id)| id.starts_with("s-at-job-"))
        .collect();
    placed.sort_by(|a, b| a.0.total_cmp(&b.0));
    let jobs: Vec<&str> = placed.iter().map(|(_, id)| *id).collect();
    assert_eq!(jobs, ["s-at-job-RectangleRegion", "s-at-job-PrintScreen"]);
    // The toast's root
    assert!(find_node(&toast, "s-shell-08").is_some(), "no toast root");
}

/// What the node `id` shows: the text typed into a field, else its label; empty when the window does not draw it.
fn label_of(tree: &Value, id: &str) -> String {
    find_node(tree, id)
        .and_then(|n| n["value"].as_str().or_else(|| n["label"].as_str()))
        .unwrap_or_default()
        .to_owned()
}

/// Covers: [UI-P-3-03] The openers of five states reach the state the old picture shows, asked of the real app: the effects
/// window holds the preset `Visual` with one `Canvas` effect and no open Add menu; the Alpha dialog of the editor is open
/// and has a rectangle (an element picture needs one); the import wizard is on its items step and the report window is open.
#[test]
fn ui_p_3_03_the_openers_reach_the_states_of_the_old_pictures() {
    // 1. The effects window
    let mut s = Session::start(&options(Launch::Plain)).expect("the app starts");
    when_idle(&mut s.client).expect("the app is idle");
    open_effects_window(&mut s).expect("the effects window opens");
    let fx = s.client.inspect("image-effects").expect("the effects tree");
    s.close();
    assert_eq!(label_of(&fx, "s-fx-preset-name"), "Visual", "the preset name");
    assert!(
        label_of(&fx, "s-fx-effect-0").contains("Canvas"),
        "the first effect"
    );
    let menu_rows = fx["nodes"]
        .as_array()
        .expect("nodes")
        .iter()
        .filter(|n| n["id"].as_str().is_some_and(|i| i.starts_with("s-fx-add-")))
        .count();
    assert_eq!(menu_rows, 0, "the Add menu is open");
    // 2. The Alpha dialog of the editor
    let mut s = Session::start(&options(Launch::Mock)).expect("the app starts");
    when_idle(&mut s.client).expect("the app is idle");
    let shot = open_editor_alpha_dialog(&mut s).expect("the Alpha dialog opens");
    let editor = s.client.inspect("editor").expect("the editor tree");
    s.close();
    assert_eq!(shot.crop_to.as_deref(), Some("s-ed-07-dialog"));
    // The dialog's rectangle is a finite box of a dialog's size
    let bounds = find_node(&editor, "s-ed-07-dialog").map(|n| n["bounds"].clone());
    let width = bounds
        .as_ref()
        .and_then(|b| Some(b[2].as_f64()? - b[0].as_f64()?));
    assert!(
        width.is_some_and(|w| (300.0..500.0).contains(&w)),
        "dialog bounds {bounds:?}"
    );
    // 3. The import wizard on its items step, then the report
    let mut s = Session::start(&options(Launch::Plain)).expect("the app starts");
    when_idle(&mut s.client).expect("the app is idle");
    open_import_wizard(&mut s).expect("the wizard opens");
    let wizard = s.client.inspect("import-wizard").expect("the wizard tree");
    s.close();
    // The items step has the item checkboxes and no folder chooser
    assert!(
        find_node(&wizard, "s-import-item-settings").is_some(),
        "no items step"
    );
    assert!(
        find_node(&wizard, "s-import-browse").is_none(),
        "still the source step"
    );
    let mut s = Session::start(&options(Launch::Plain)).expect("the app starts");
    when_idle(&mut s.client).expect("the app is idle");
    open_import_report(&mut s).expect("the report opens");
    let report = s.client.inspect("import-report").expect("the report tree");
    s.close();
    // The report window is the report (its title and Copy report button); what it lists is drawn as plain text that the
    // accessibility tree does not carry, so the sections are checked on the picture
    let labels: String = report["nodes"]
        .as_array()
        .expect("nodes")
        .iter()
        .filter_map(|n| n["label"].as_str())
        .collect::<Vec<_>>()
        .join("|");
    assert!(labels.contains("Import report"), "report labels: {labels}");
    assert!(labels.contains("Copy report"), "report labels: {labels}");
}

/// Covers: [UI-P-3-04] The sign-in window shows its waiting text while the browser runs, and the remote storage browser lists
/// the server's folder: `old` (a folder) and `b.png` (an empty file), as the old picture shows.
#[test]
fn ui_p_3_04_the_listener_waits_and_the_remote_listing_has_its_two_rows() {
    // 1. The sign-in window
    let mut s = Session::start(&options(Launch::Plain)).expect("the app starts");
    when_idle(&mut s.client).expect("the app is idle");
    open_oauth_listener(&mut s).expect("the sign-in window opens");
    let listener = s.client.inspect("oauth-listener").expect("the listener tree");
    s.close();
    assert_eq!(
        label_of(&listener, "s-dest-02-text"),
        "Waiting for authorization in your browser to complete..."
    );
    // 2. The remote storage browser
    let mut s = Session::start(&options(Launch::Plain)).expect("the app starts");
    when_idle(&mut s.client).expect("the app is idle");
    open_remote_listing(&mut s).expect("the listing opens");
    let browser = s.client.inspect("remote-storage").expect("the browser tree");
    s.close();
    SFTP_HOSTS.lock().unwrap_or_else(|e| e.into_inner()).clear();
    // The two entries are drawn, and the status line counts one file and one folder (the texts come in no fixed order)
    let texts = sx_e2e_client::screens::texts_in(&browser);
    // Each wanted text is drawn somewhere in the browser
    for wanted in ["old", "b.png", "1 file(s), 1 folder(s) • 0 B total"] {
        assert!(texts.iter().any(|t| t == wanted), "no `{wanted}` in {texts:?}");
    }
    // One row per entry
    assert!(find_node(&browser, "s-rs-row-1").is_some(), "no second row");
    assert!(find_node(&browser, "s-rs-row-2").is_none(), "a third row");
}

/// Covers: [UI-P-3-05] The response window of a finished custom-uploader task shows the link the mock host answered.
#[test]
fn ui_p_3_05_the_response_window_shows_the_link_of_the_finished_upload() {
    let mut s = Session::start(&options(Launch::Mock)).expect("the app starts");
    when_idle(&mut s.client).expect("the app is idle");
    open_response_window(&mut s).expect("the response window opens");
    let texts = sx_e2e_client::screens::texts_in(&s.client.inspect("response").expect("the response tree"));
    s.close();
    // The window's title and the link of the upload that finished
    assert!(texts.iter().any(|t| t == "Upload response"), "texts: {texts:?}");
    assert!(
        texts.iter().any(|t| t == RESPONSE_LINK),
        "no `{RESPONSE_LINK}` in {texts:?}"
    );
}

/// Waits until `prompts.result {id}` says the asked prompt was answered, and returns the answer.
fn prompt_answer(s: &mut Session, id: &Value) -> Result<Value, String> {
    wait_for(Duration::from_secs(10), "the prompt's answer", || {
        let reply = s.client.call("prompts.result", json!({ "id": id })).ok()?;
        // Not answered yet: the reply says so
        (reply["done"] == true).then(|| reply["answer"].clone())
    })
}

/// Covers: [UI-P-5-01] The prompt hooks reach the two dialogs nothing in the product asks yet: `prompts.select` opens the select
/// dialog (root `s-com-05`) and its option buttons answer the chosen id, Esc answers "dismissed"; `prompts.error` opens the error
/// window (root `s-com-04`) and its Continue button answers `Continue`. `prompts.result` says "not yet" until then.
#[test]
fn ui_p_5_01_the_prompt_hooks_open_the_select_and_error_dialogs_and_return_the_answer() {
    let mut s = Session::start(&options(Launch::Plain)).expect("the app starts");
    when_idle(&mut s.client).expect("the app is idle");
    let options = json!([
        { "id": "a", "label": "Alpha" }, { "id": "b", "label": "Beta" }, { "id": "c", "label": "Gamma" },
    ]);
    // 1. The select dialog: open, unanswered, then option 2 answers `b`
    let ask = s
        .client
        .call(
            "prompts.select",
            json!({ "title": "Choose a preset", "message": "Pick one.", "options": options }),
        )
        .expect("prompts.select");
    let id = ask["id"].clone();
    wait_id(&mut s, "dialog", "s-com-05").expect("the select dialog opens");
    let waiting = s
        .client
        .call("prompts.result", json!({ "id": id }))
        .expect("prompts.result");
    assert_eq!(waiting["done"], false, "answered before a click");
    click_in(&mut s, "dialog", "s-com-05-opt-1").expect("the option click");
    assert_eq!(
        prompt_answer(&mut s, &id).expect("an answer"),
        json!({ "selected": "b" })
    );
    // 2. The same dialog dismissed with Esc answers no id
    let ask = s
        .client
        .call(
            "prompts.select",
            json!({ "title": "Choose a preset", "options": options }),
        )
        .expect("prompts.select");
    let id = ask["id"].clone();
    wait_id(&mut s, "dialog", "s-com-05").expect("the select dialog opens again");
    s.client
        .call("ui.key", json!({ "key": "Escape", "viewport": "dialog" }))
        .expect("Esc");
    assert_eq!(
        prompt_answer(&mut s, &id).expect("an answer"),
        json!({ "selected": null })
    );
    // 3. The error window and its Continue button
    let ask = s
        .client
        .call(
            "prompts.error",
            json!({ "message": "Something broke", "details": "at line 1", "unhandled": true,
                    "can_send_bug_report": true, "has_log_file": true }),
        )
        .expect("prompts.error");
    let id = ask["id"].clone();
    wait_id(&mut s, "dialog", "s-com-04").expect("the error window opens");
    click_in(&mut s, "dialog", "s-com-04-continue").expect("the Continue click");
    let answer = prompt_answer(&mut s, &id).expect("an answer");
    s.close();
    assert_eq!(answer, json!({ "action": "Continue" }));
}

/// The rectangle `[x0, y0, x1, y1]` of the node `id` in an inspected tree.
fn rect_of(tree: &Value, id: &str) -> Option<[f64; 4]> {
    let b = &find_node(tree, id)?["bounds"];
    Some([b[0].as_f64()?, b[1].as_f64()?, b[2].as_f64()?, b[3].as_f64()?])
}

/// Covers: [UI-F-1-01] The select dialog is the `$TS` component (`select-box.tsx`, window 480 x 360): it has the head with the request's
/// title, an optional muted message, one button per option all as wide as the body (the window less 2 x 20 px) and stacked, the first
/// one holding the keyboard focus. Covers: [UI-F-1-04] without a message there is no message node.
#[test]
fn ui_f_1_01_the_select_dialog_has_a_head_and_full_width_option_buttons() {
    let mut s = Session::start(&options(Launch::Plain)).expect("the app starts");
    when_idle(&mut s.client).expect("the app is idle");
    let options = json!([
        { "id": "a", "label": "Alpha" }, { "id": "b", "label": "Beta" }, { "id": "c", "label": "Gamma" },
    ]);
    // 1. With a message
    s.client
        .call(
            "prompts.select",
            json!({ "title": "Choose a preset", "message": "Which one should be used?", "options": options }),
        )
        .expect("prompts.select");
    wait_id(&mut s, "dialog", "s-com-05").expect("the select dialog opens");
    let tree = s.client.inspect("dialog").expect("the dialog tree");
    // The window is 480 x 360 (the root node fills it)
    let root = rect_of(&tree, "s-com-05").expect("the root's bounds");
    assert!(
        (root[2] - root[0] - 480.0).abs() < 2.0 && (root[3] - root[1] - 360.0).abs() < 2.0,
        "the dialog is {:?}",
        root
    );
    // The head: the title text and the muted message are in the tree
    let texts: Vec<String> = tree["nodes"]
        .as_array()
        .map(|nodes| {
            nodes
                .iter()
                .filter_map(|n| n["label"].as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    assert!(
        texts.iter().any(|t| t == "Choose a preset"),
        "no title in {texts:?}"
    );
    assert!(
        find_node(&tree, "s-com-05-message").is_some(),
        "the message line is missing"
    );
    // Three buttons: each 440 px wide (480 less 2 x 20), at the same x, one under the other
    let buttons: Vec<[f64; 4]> = (0..3)
        .map(|n| rect_of(&tree, &format!("s-com-05-opt-{n}")).expect("an option button"))
        .collect();
    // Each is as wide as the body and starts at its left edge
    for (n, b) in buttons.iter().enumerate() {
        assert!(
            (b[2] - b[0] - 440.0).abs() < 2.0,
            "button {n} is {:?} wide",
            b[2] - b[0]
        );
        assert!(
            (b[0] - root[0] - 20.0).abs() < 2.0,
            "button {n} starts at {}",
            b[0] - root[0]
        );
    }
    assert!(
        buttons[0][3] <= buttons[1][1] && buttons[1][3] <= buttons[2][1],
        "the buttons are not stacked: {buttons:?}"
    );
    // The first option holds the keyboard focus
    assert_eq!(
        tree["focus"], "s-com-05-opt-0",
        "the focus is on {}",
        tree["focus"]
    );
    // 2. Without a message there is no message node (a second dialog in the same app)
    s.client
        .call("ui.key", json!({ "key": "Escape", "viewport": "dialog" }))
        .expect("Esc");
    s.client
        .call(
            "prompts.select",
            json!({ "title": "Choose a preset", "options": options }),
        )
        .expect("prompts.select");
    wait_id(&mut s, "dialog", "s-com-05-opt-0").expect("the select dialog opens again");
    let bare = s.client.inspect("dialog").expect("the dialog tree");
    s.close();
    assert!(
        find_node(&bare, "s-com-05-message").is_none(),
        "a message node without a message"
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
#[cfg_attr(
    target_os = "linux",
    ignore = "X11 keeps no picture of a covered window: `app.windowshot` crops the screen there (its documented fallback)"
)]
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
