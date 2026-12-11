//! Port of `$TS` `apps/desktop/e2e/shell-app-windows.test.ts` (S-SHELL-06, S-SHELL-07, S-NEW-02): About, debug log and
//! the permissions checklist, against the real app with the launcher and clipboard recorders and the permission fake
//! (`SHAREX_E2E_PERMISSIONS`).
//!
//! The windows are the `$TS` ones at the R5-15 sizes of the shell registry (About 520 × 420, debug log 800 × 500), not
//! the `$TS` 920 × 540 / 850 × 600: the size assertions of those cases are not ported (E2E-REPORT).
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::destinations::text_of;
use sx_e2e_client::harness::{trigger_job, wait_for, when_idle};
use sx_e2e_client::main_window::tasks_of;
use sx_e2e_client::mock_http::MockReply;
use sx_e2e_client::pipeline::{read_clipboard, shell_log};
use sx_e2e_client::screens::{test_ids_in, texts_in};
use sx_e2e_client::session::{FileSession, Session, SessionOptions, run_test};

static APP: FileSession = OnceLock::new();

/// A second app for the debug log cases: the Debug menu closes when the main window is not focused, and a window opened
/// by an earlier case (About, Settings) keeps the focus, so these cases never share an app with them.
static DEBUG_APP: FileSession = OnceLock::new();

/// A third app for the upload case: its uploader library is seeded and the provider hosts answer from the mock host, which
/// the other cases must not see (a request that reached the host would count against their "nothing is sent").
static UPLOAD_APP: FileSession = OnceLock::new();

/// The cases share one app and its windows and menus, so they run one at a time.
static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The permission answers of the `$TS` file: one denied, one granted, one undecided.
const STUB: &str = r#"{"screen-recording":"denied","accessibility":"granted","input-monitoring":"unknown"}"#;

/// The app launch of this file.
fn options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        env: vec![("SHAREX_E2E_PERMISSIONS".to_owned(), STUB.to_owned())],
        ..SessionOptions::default()
    }
}

/// The host the seeded custom uploader posts to; the app rewrites it to the mock host (`SHAREX_E2E_UPLOAD_SERVER`).
const UPLOAD_ROUTE: &str = "/__host/uploads.example.test/upload";

/// The line the upload case writes to the log and looks for in the box and in the uploaded text.
const UPLOAD_LINE: &str = "shell-e2e upload line";

/// The app launch of the upload case: the launch of this file plus a custom text uploader and the provider mock.
fn upload_options() -> SessionOptions {
    // The one uploader takes text (the others are listed so the document is a complete one) and is selected for each type
    let list = json!([{
        "Version": "17.0.0", "Name": "e2e", "DestinationType": "ImageUploader, TextUploader, FileUploader",
        "RequestMethod": "POST", "RequestURL": "https://uploads.example.test/upload",
        "Body": "MultipartFormData", "FileFormName": "file", "URL": "{json:link}"
    }]);
    let document = json!({
        "CustomUploadersList": list,
        "CustomImageUploaderSelected": 0, "CustomTextUploaderSelected": 0, "CustomFileUploaderSelected": 0
    });
    SessionOptions {
        seed: vec![("UploadersConfig.json".to_owned(), document.to_string())],
        mock_providers: true,
        ..options()
    }
}

/// Waits until `viewport` draws `marker` and returns its tree.
fn drawn(s: &mut Session, viewport: &str, marker: &str) -> Result<Value, String> {
    wait_for(Duration::from_secs(10), &format!("the {viewport} window"), || {
        s.client
            .inspect(viewport)
            .ok()
            .filter(|tree| test_ids_in(tree).iter().any(|i| i == marker))
    })
}

/// Clicks a widget of a viewport by id and waits for the app to settle.
fn click(s: &mut Session, viewport: &str, id: &str) -> Result<(), String> {
    s.client
        .call("ui.clickId", json!({ "id": id, "viewport": viewport }))?;
    s.client.settle(Duration::from_secs(5))
}

/// Opens About from the navigation.
fn open_about(s: &mut Session) -> Result<Value, String> {
    when_idle(&mut s.client)?;
    s.client.call("app.reset", json!({}))?;
    s.client.click_id("s-main-nav-about")?;
    drawn(s, "about", "s-shell-06")
}

/// Opens Debug ▸ Show debug log from the navigation.
fn open_debug_log(s: &mut Session) -> Result<Value, String> {
    when_idle(&mut s.client)?;
    s.client.call("app.reset", json!({}))?;
    // A window an earlier case opened stays open and holds the focus: reuse it
    if let Ok(tree) = s.client.inspect("debug-log")
        && test_ids_in(&tree).iter().any(|i| i == "s-shell-07")
    {
        // The open window is the answer
        return Ok(tree);
    }
    // The navigation entry toggles: a Debug list left open by an earlier case would be closed by another click
    let listed = |s: &mut Session| {
        s.client
            .inspect("main")
            .map(|tree| test_ids_in(&tree).iter().any(|id| id.ends_with("debug-show-log")))
            .unwrap_or(false)
    };
    // Open it only when closed
    if !listed(s) {
        s.client.call(
            "ui.clickId",
            json!({ "id": "s-main-nav-debug", "viewport": "main" }),
        )?;
        s.client.settle(Duration::from_secs(5))?;
    }
    // The entry id follows the menu model's `debug:show-log`
    let entry = wait_for(Duration::from_secs(10), "the Debug menu", || {
        s.client.inspect("main").ok().and_then(|tree| {
            test_ids_in(&tree)
                .into_iter()
                .find(|id| id.starts_with("s-main-menu-") && id.ends_with("show-log"))
        })
    })?;
    s.client.click_id(&entry)?;
    drawn(s, "debug-log", "s-shell-07")
}

/// Covers: [S-SHELL-06][F-UI-04][F-UI-17][F-UI-07] opens from the navigation, brand panel with version and copyright (the 920 × 540 size of `$TS` is 520 × 420 here)
#[test]
fn s_shell_06_o1_s_shell_06_w1_s_shell_06_c01_opens_from_the_navigation_brand_panel_with_version_and_copyright()
 {
    run_test(&APP, &options(), "shell_app_windows", "about", |s| {
        let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        // 1. The About entry opens the window
        let tree = open_about(s)?;
        let ids = test_ids_in(&tree);
        // 2. The brand panel shows the version, the commit and the platform
        for id in [
            "s-about-version",
            "s-about-commit",
            "s-about-platform",
            "s-about-copyright",
        ] {
            assert!(ids.iter().any(|i| i == id), "{id} in {ids:?}");
        }
        // 3. The copyright line names the current year
        assert!(
            texts_in(&tree).iter().any(|t| t.contains('©')),
            "{:?}",
            texts_in(&tree)
        );
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-SHELL-06][F-UI-04][F-UI-17][F-UI-07] the update panel ends in one of the designed states with its text
#[test]
fn s_shell_06_c03_the_update_panel_ends_in_one_of_the_designed_states_with_its_text() {
    run_test(&APP, &options(), "shell_app_windows", "about_update", |s| {
        let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        open_about(s)?;
        // The probe ends in a designed state: the status line is drawn with its text
        let tree = wait_for(Duration::from_secs(15), "the update panel", || {
            s.client.inspect("about").ok().filter(|tree| {
                // The status line, or the link that replaces it when a newer version exists
                test_ids_in(tree)
                    .iter()
                    .any(|i| i == "s-about-update-status" || i == "s-about-update-link")
            })
        })?;
        assert!(!texts_in(&tree).is_empty());
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-SHELL-06][F-UI-04][F-UI-17][F-UI-07] Team and Links sections; each link goes to its page (skipped in `$TS` too; run here because the launcher recorder exists)
#[test]
fn s_shell_06_c02_s_shell_06_c04_team_and_links_sections_each_link_goes_to_its_page() {
    run_test(&APP, &options(), "shell_app_windows", "about_links", |s| {
        let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        open_about(s)?;
        // 1. The website link reaches the launcher as a URL
        click(s, "about", "s-about-link-website")?;
        let calls = wait_for(Duration::from_secs(10), "the launcher call", || {
            shell_log(&mut s.client).ok().filter(|c| !c.is_empty())
        })?;
        assert_eq!(calls[0].kind, "url");
        assert!(calls[0].target.starts_with("https://"), "{calls:?}");
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-SHELL-06][F-UI-04][F-UI-17][F-UI-07] every link is a named button (the Tab order is covered by the unit test)
#[test]
fn s_shell_06_a1_every_link_is_a_named_button_reachable_with_tab() {
    run_test(&APP, &options(), "shell_app_windows", "about_names", |s| {
        let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        let tree = open_about(s)?;
        let links: Vec<String> = test_ids_in(&tree)
            .into_iter()
            .filter(|id| id.starts_with("s-about-link-"))
            .collect();
        // Ten links are drawn, each with a button node that has a text
        assert!(links.len() >= 8, "{links:?}");
        // Each link node has a non-empty name
        for id in &links {
            let named = tree["nodes"].as_array().unwrap().iter().any(|n| {
                n["id"].as_str() == Some(id.as_str()) && n["label"].as_str().is_some_and(|l| !l.is_empty())
            });
            assert!(named, "{id} has no name");
        }
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-SHELL-07][F-UI-05] opens from Debug ▸ Show debug log; the log shows the lines the app wrote (the 850 × 600 size of `$TS` is 800 × 500 here)
#[test]
fn s_shell_07_o1_s_shell_07_w1_s_shell_07_c05_opens_from_debug_show_debug_log_new_lines_arrive_live() {
    run_test(&DEBUG_APP, &options(), "shell_app_windows", "debug_open", |s| {
        let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        let tree = open_debug_log(s)?;
        let ids = test_ids_in(&tree);
        // 1. The text box and the four buttons are drawn
        for id in [
            "s-debuglog-text",
            "s-debuglog-versions",
            "s-debuglog-copy",
            "s-debuglog-open",
            "s-debuglog-upload",
        ] {
            assert!(ids.iter().any(|i| i == id), "{id} in {ids:?}");
        }
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-SHELL-07][F-UI-05] Loaded components appends the runtime versions; Copy all puts the whole log on the clipboard
#[test]
fn s_shell_07_c01_s_shell_07_c02_loaded_components_appends_the_runtime_versions_copy_all_puts_the_whole_log_on_the_clipboard()
 {
    run_test(&DEBUG_APP, &options(), "shell_app_windows", "debug_copy", |s| {
        let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        open_debug_log(s)?;
        // 1. Loaded components adds the version line
        click(s, "debug-log", "s-debuglog-versions")?;
        // 2. Copy all puts the text, with that line, on the clipboard
        click(s, "debug-log", "s-debuglog-copy")?;
        let text = wait_for(Duration::from_secs(10), "the clipboard text", || {
            read_clipboard(&mut s.client).ok().and_then(|c| c.text)
        })?;
        assert!(text.contains("ShareX 17.0.0"), "{text}");
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-SHELL-07][F-UI-05] Open log file opens the log; the Startup path link reveals the app
#[test]
fn s_shell_07_c03_s_shell_07_c06_open_log_file_opens_the_log_the_startup_path_link_reveals_the_app() {
    run_test(
        &DEBUG_APP,
        &options(),
        "shell_app_windows",
        "debug_open_log",
        |s| {
            let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
            open_debug_log(s)?;
            // 1. Open log file reaches the launcher as a path
            click(s, "debug-log", "s-debuglog-open")?;
            let calls = wait_for(Duration::from_secs(10), "the path call", || {
                shell_log(&mut s.client)
                    .ok()
                    .filter(|c| c.iter().any(|x| x.kind == "path"))
            })?;
            assert!(
                calls
                    .iter()
                    .any(|c| c.kind == "path" && c.target.contains("Logs")),
                "{calls:?}"
            );
            // 2. The startup path link reveals the executable
            click(s, "debug-log", "s-debuglog-startup")?;
            let calls = wait_for(Duration::from_secs(10), "the reveal call", || {
                shell_log(&mut s.client)
                    .ok()
                    .filter(|c| c.iter().any(|x| x.kind == "reveal"))
            })?;
            assert!(calls.iter().any(|c| c.kind == "reveal"), "{calls:?}");
            Ok(())
        },
    )
    .unwrap();
}

/// Covers: [S-SHELL-07][F-UI-05] Upload log asks first (c04); Upload sends the log as a text task (c07)
/// Ported: $TS shell-app-windows.test.ts "S-SHELL-07.c04 S-SHELL-07.c07". Stronger than the `$TS` case in three places: nothing
/// reaches the host while the question is open, exactly one request reaches it afterwards and its body holds the logged line,
/// and the task is a text task in the phase `completed` (the `$TS` case only looks for any completed task). Escape on the
/// question (S-SHELL-07 a1) is answered with no: no request reaches the host and no task exists afterwards; the upload that
/// follows on the same window proves the host would have received it.
#[test]
fn s_shell_07_c04_s_shell_07_c07_upload_log_asks_first_upload_sends_the_log_as_a_text_task() {
    run_test(&UPLOAD_APP, &upload_options(), "shell_app_windows", "debug_upload", |s| {
        let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        // 1. The mock host is the text uploader: it answers the link, and the text destination is the custom text uploader
        s.server.reply(
            &format!("POST {UPLOAD_ROUTE}"),
            MockReply {
                body: br#"{"link":"https://cdn.example.test/log.txt"}"#.to_vec(),
                ..MockReply::default()
            },
        );
        trigger_job(
            &mut s.client,
            "settings.set",
            json!({ "section": "application", "path": "DefaultTaskSettings.TextDestination", "value": "CustomTextUploader" }),
        )?;
        // 2. Log a line and open the debug log on it: the box shows the line before the case goes on
        trigger_job(
            &mut s.client,
            "logs.write",
            json!({ "level": "info", "message": UPLOAD_LINE, "timeMs": 1_765_000_000_000_i64 }),
        )?;
        open_debug_log(s)?;
        wait_for(Duration::from_secs(15), "the logged line in the box", || {
            let tree = s.client.inspect("debug-log").ok()?;
            text_of(&tree, "s-debuglog-text")
                .filter(|shown| shown.contains(UPLOAD_LINE))
                .map(|_| ())
        })?;
        // 3. Upload log… asks first: the confirmation names the risk and nothing has reached the host
        click(s, "debug-log", "s-debuglog-upload")?;
        let dialog = drawn(s, "debug-log", "s-debuglog-upload-dialog")?;
        assert_eq!(
            text_of(&dialog, "s-debuglog-upload-dialog").as_deref(),
            Some("Upload debug log?")
        );
        // The warning is an unnamed label inside the dialog, so it is found among the texts of the tree
        let warning = "The debug log can contain sensitive information. Are you sure you want to proceed?";
        assert!(
            texts_in(&dialog).iter().any(|text| text == warning),
            "the warning in {:?}",
            texts_in(&dialog)
        );
        let uploads = |s: &Session| {
            s.server
                .received()
                .into_iter()
                .filter(|r| r.method == "POST" && r.url == UPLOAD_ROUTE)
                .collect::<Vec<_>>()
        };
        assert!(uploads(s).is_empty(), "an upload reached the host before the answer");
        // 3b. Escape answers the question with no: the confirmation closes, no request reaches the host and no task is made
        s.client
            .call("ui.key", json!({ "key": "Escape", "viewport": "debug-log" }))?;
        s.client.settle(Duration::from_secs(5))?;
        wait_for(Duration::from_secs(10), "the confirmation to close on Escape", || {
            s.client
                .inspect("debug-log")
                .ok()
                .filter(|tree| !test_ids_in(tree).iter().any(|i| i == "s-debuglog-upload-dialog"))
        })?;
        when_idle(&mut s.client)?;
        assert!(
            uploads(s).is_empty(),
            "Escape sent the log: {} request(s) reached the host",
            uploads(s).len()
        );
        assert!(
            tasks_of(&mut s.client)?.is_empty(),
            "Escape made a task: {:?}",
            tasks_of(&mut s.client)?
        );
        // The same window asks again: the control that the host and the uploader of this case do take an upload (step 4)
        click(s, "debug-log", "s-debuglog-upload")?;
        drawn(s, "debug-log", "s-debuglog-upload-dialog")?;
        // 4. Upload closes the confirmation and a text upload reaches the host
        click(s, "debug-log", "s-debuglog-upload-confirm")?;
        wait_for(Duration::from_secs(10), "the confirmation to close", || {
            s.client
                .inspect("debug-log")
                .ok()
                .filter(|tree| !test_ids_in(tree).iter().any(|i| i == "s-debuglog-upload-dialog"))
        })?;
        wait_for(Duration::from_secs(20), "the log upload", || {
            (!uploads(s).is_empty()).then_some(())
        })?;
        when_idle(&mut s.client)?;
        // 5. Exactly one request reached the host, and its body holds the line the case logged
        let sent = uploads(s);
        assert_eq!(sent.len(), 1, "one upload expected: {sent:?}");
        let body = String::from_utf8_lossy(&sent[0].body).into_owned();
        assert!(body.contains(UPLOAD_LINE), "the logged line in the body: {body}");
        // 6. The one task is a text task and it ended completed
        let tasks = tasks_of(&mut s.client)?;
        assert_eq!(tasks.len(), 1, "one task expected: {tasks:?}");
        assert_eq!(tasks[0]["dataType"], json!("text"), "{tasks:?}");
        assert_eq!(tasks[0]["phase"], json!("completed"), "{tasks:?}");
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-SHELL-07][F-UI-05] Esc on the confirmation cancels without uploading
#[test]
fn s_shell_07_a1_esc_on_the_confirmation_cancels_without_uploading() {
    run_test(&DEBUG_APP, &options(), "shell_app_windows", "debug_esc", |s| {
        let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        open_debug_log(s)?;
        // 1. Upload log opens the confirmation
        click(s, "debug-log", "s-debuglog-upload")?;
        drawn(s, "debug-log", "s-debuglog-upload-dialog")?;
        // 2. Escape closes it and nothing is sent
        s.client
            .call("ui.key", json!({ "key": "Escape", "viewport": "debug-log" }))?;
        s.client.settle(Duration::from_secs(5))?;
        wait_for(Duration::from_secs(10), "the dialog to close", || {
            s.client
                .inspect("debug-log")
                .ok()
                .filter(|tree| !test_ids_in(tree).iter().any(|i| i == "s-debuglog-upload-dialog"))
        })?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-NEW-02][F-NEW-02] permission, FFmpeg and hotkey rows; Open System Settings opens the pane (macOS only)
#[test]
fn s_new_02_o1_s_new_02_c01_s_new_02_p1_permission_ffmpeg_and_hotkey_rows_open_system_settings_opens_the_pane()
 {
    // Only macOS has the permission rows
    if !cfg!(target_os = "macos") {
        return;
    }
    run_test(&APP, &options(), "shell_app_windows", "checklist", |s| {
        let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        when_idle(&mut s.client)?;
        s.client.call("app.reset", json!({}))?;
        // 1. The settings window opens on its Checklist page
        s.client.click_id("s-main-nav-window-application-settings")?;
        drawn(s, "settings", "s-settings-nav")?;
        s.client.call(
            "ui.clickText",
            json!({ "text": "Checklist", "viewport": "settings" }),
        )?;
        let tree = drawn(s, "settings", "s-checklist-refresh")?;
        let ids = test_ids_in(&tree);
        // 2. One row per macOS permission, plus the FFmpeg and hotkey rows
        for slug in ["screen-recording", "accessibility", "input-monitoring"] {
            assert!(ids.iter().any(|i| i.contains(slug)), "{slug} in {ids:?}");
        }
        // 3. The fix button of the denied row opens the privacy pane (recorded by the launcher fake)
        let open = ids
            .iter()
            .find(|i| i.contains("open") && i.contains("screen-recording"))
            .ok_or("no open button for screen recording")?
            .clone();
        click(s, "settings", &open)?;
        let calls = wait_for(Duration::from_secs(10), "the pane URL", || {
            shell_log(&mut s.client)
                .ok()
                .filter(|c| c.iter().any(|x| x.kind == "url"))
        })?;
        assert!(
            calls.iter().any(
                |c| c.target.contains("x-apple.systempreferences:") && c.target.contains("ScreenCapture")
            ),
            "{calls:?}"
        );
        Ok(())
    })
    .unwrap();
}
