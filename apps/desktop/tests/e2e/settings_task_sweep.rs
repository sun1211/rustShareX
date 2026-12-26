//! The default task settings sweep of `$TS` `settings-task-sweep.test.ts` (B-21, card R5-21): every page of the default
//! task settings window is opened, each control's state is compared with the page model, every editable control is
//! changed, saved and put back (`settings_sweep.rs`).
//!
//! A click on a parent row opens the parent's own page (UI-F-7-01), so the parent pages are swept too; only Tools holds controls
//! of its own there (the Screen color picker card), General, Image, Capture and Upload hold buttons and hints.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::path::Path;
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::harness::{device_lister, read_application_config, trigger_job, wait_for};
use sx_e2e_client::session::{FileSession, SessionOptions, run_test};
use sx_feature_workflows::task::pages::{Mode, pages};

#[path = "settings_sweep.rs"]
mod settings_sweep;
use settings_sweep::{TASK, goto_page, materialise_config, node, open_window, reveal, sweep_page};

static APP: FileSession = OnceLock::new();
/// The app whose FFmpeg lists devices (`FAKE_FFMPEG_DEVICES`).
static DEVICES_APP: FileSession = OnceLock::new();
/// The app of the OCR language case.
static OCR_APP: FileSession = OnceLock::new();

/// The app launch of this file.
fn options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        ..SessionOptions::default()
    }
}

/// One sweep test per page of the default task settings window that holds controls.
macro_rules! page_sweep {
    ($name:ident, $page:literal) => {
        /// Covers: [P3-32][S-SET-02][F-UI-19] every control's state, and every change saves to DefaultTaskSettings and reverts
        #[test]
        fn $name() {
            run_test(&APP, &options(), "settings_task_sweep", $page, |s| {
                // 1. The saved file holds every default, then the window opens
                materialise_config(s)?;
                open_window(s, &TASK)?;
                let all = pages(Mode::Default);
                let page = all
                    .iter()
                    .find(|p| p.id == $page)
                    .ok_or("page not in the model")?;
                // 2. The sweep finds no difference from the model and every change saves and reverts
                let report = sweep_page(s, &TASK, page)?;
                assert!(report.problems.is_empty(), "{:#?}", report);
                Ok(())
            })
            .unwrap();
        }
    };
}

// The parent pages with controls of their own: Tools (the Screen color picker card). General, Image, Capture and Upload hold only buttons and hints.
page_sweep!(page_t_tools, "t-tools");
page_sweep!(page_t_general_notifications, "t-general-notifications");
page_sweep!(page_t_image_effects, "t-image-effects");
page_sweep!(page_t_image_thumbnail, "t-image-thumbnail");
page_sweep!(page_t_capture_region, "t-capture-region");
page_sweep!(page_t_capture_screen_recorder, "t-capture-screen-recorder");
page_sweep!(page_t_capture_ocr, "t-capture-ocr");
page_sweep!(page_t_upload_file_naming, "t-upload-file-naming");
page_sweep!(page_t_upload_clipboard, "t-upload-clipboard");
page_sweep!(page_t_upload_filters, "t-upload-filters");
page_sweep!(page_t_tools_image_editor, "t-tools-image-editor");
page_sweep!(page_t_tools_mouse_highlighter, "t-tools-mouse-highlighter");
page_sweep!(page_t_actions, "t-actions");
page_sweep!(page_t_watch_folders, "t-watch-folders");
page_sweep!(page_t_advanced, "t-advanced");

/// The saved toast buttons of the default task settings.
fn saved_buttons(s: &sx_e2e_client::session::Session) -> Option<usize> {
    let config = read_application_config(&s.personal_folder).ok().flatten()?;
    config["DefaultTaskSettings"]["GeneralSettings"]["ToastWindowButtons"]
        .as_array()
        .map(Vec::len)
}

/// Clicks a widget of the task settings window.
fn click(s: &mut sx_e2e_client::session::Session, id: &str) -> Result<Value, String> {
    let reply = s
        .client
        .call("ui.clickId", json!({ "id": id, "viewport": "task-settings" }))?;
    s.client.settle(Duration::from_secs(5))?;
    Ok(reply)
}

/// Adds the first action of the add menu to the open overlay's draft.
fn add_first_button(s: &mut sx_e2e_client::session::Session) -> Result<(), String> {
    click(s, "s-toastbuttons-add")?;
    click(s, "s-toast-buttons-menu")?;
    click(s, "s-toast-buttons-menu-opt-0")?;
    // A picked action closes the menu
    let after = s.client.inspect("task-settings")?;
    // The menu node must be gone after the pick
    if node(&after, "s-toast-buttons-menu").is_some() {
        return Err("the add menu stayed open after a pick".to_owned());
    }
    Ok(())
}

/// Covers: [S-SET-02c] Notifications ▸ Configure… edits the toast buttons in the overlay; Save writes them, Cancel does not
#[test]
fn notifications_configure_edits_the_toast_buttons_in_the_overlay_save_writes_them_cancel_does_not() {
    run_test(&APP, &options(), "settings_task_sweep", "toast-buttons", |s| {
        materialise_config(s)?;
        open_window(s, &TASK)?;
        goto_page(s, &TASK, "t-general-notifications")?;
        let count = saved_buttons(s).ok_or("no saved toast buttons")?;
        // 1. Save writes: open the overlay, add a button from the menu, save
        reveal(s, &TASK, "s-toast-buttons-configure")?;
        click(s, "s-toast-buttons-configure")?;
        add_first_button(s)?;
        click(s, "s-sset02c-save")?;
        wait_for(Duration::from_secs(15), "the buttons saved", || {
            (saved_buttons(s) == Some(count + 1)).then_some(())
        })?;
        // The overlay closes over the next frames
        std::thread::sleep(Duration::from_secs(1));
        // 2. Cancel discards: the new row is removed in the draft, then cancelled
        reveal(s, &TASK, "s-toast-buttons-configure")?;
        click(s, "s-toast-buttons-configure")?;
        click(s, &format!("s-toast-button-{count}"))?;
        click(s, "s-toastbuttons-remove")?;
        click(s, "s-sset02c-cancel")?;
        // The overlay is gone and the saved list still has the new row
        let tree = s.client.inspect("task-settings")?;
        assert!(node(&tree, "s-sset02c").is_none(), "the overlay is still open");
        std::thread::sleep(Duration::from_secs(2));
        assert_eq!(saved_buttons(s), Some(count + 1), "Cancel wrote the buttons");
        // 3. Remove the saved one again so the page stays at the defaults
        reveal(s, &TASK, "s-toast-buttons-configure")?;
        click(s, "s-toast-buttons-configure")?;
        click(s, &format!("s-toast-button-{count}"))?;
        click(s, "s-toastbuttons-remove")?;
        click(s, "s-sset02c-save")?;
        wait_for(Duration::from_secs(15), "the buttons restored", || {
            (saved_buttons(s) == Some(count)).then_some(())
        })?;
        Ok(())
    })
    .unwrap();
}

/// The fake FFmpeg (`cargo xtask fixtures build-fake-ffmpeg`, folder `target/fake-ffmpeg`); it stands for the FFmpeg the user chose.
fn fake_ffmpeg() -> String {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!(
            "../../target/fake-ffmpeg/ffmpeg{}",
            std::env::consts::EXE_SUFFIX
        ))
        .canonicalize()
        .expect("run `cargo xtask fixtures build-fake-ffmpeg` first")
        .to_string_lossy()
        .into_owned()
}

/// Opens the combo `id` of the task settings window and returns the labels of its entries, in order.
fn combo_labels(s: &mut sx_e2e_client::session::Session, id: &str) -> Result<Vec<String>, String> {
    reveal(s, &TASK, id)?;
    click(s, id)?;
    // The entries are drawn in a popup next to the combo
    let tree = wait_for(Duration::from_secs(10), "the combo's entries", || {
        s.client
            .inspect("task-settings")
            .ok()
            .filter(|t| node(t, &format!("{id}-opt-0")).is_some())
    })?;
    let mut labels = Vec::new();
    // The entries are numbered from 0 until one is missing
    while let Some(entry) = node(&tree, &format!("{id}-opt-{}", labels.len())) {
        labels.push(entry["label"].as_str().unwrap_or_default().to_owned());
    }
    // Picking the first entry (the default, which is the stored one) closes the popup without a change
    click(s, &format!("{id}-opt-0"))?;
    Ok(labels)
}

/// Covers: [S-SET-02][F-UI-19] the three recorder device combos list "Default" first and then the devices FFmpeg reports; the Mouse
/// highlighter options… button opens its page
#[test]
fn screen_recorder_device_combos_list_default_first_mouse_highlighter_options_opens_its_page() {
    // The fake lister is the only program on the app's PATH, so it is the one the listing finds
    let folder = device_lister(std::path::Path::new(&fake_ffmpeg())).unwrap();
    let options = SessionOptions {
        env: vec![
            ("FAKE_FFMPEG_DEVICES".to_owned(), "1".to_owned()),
            ("PATH".to_owned(), folder),
        ],
        ..options()
    };
    run_test(
        &DEVICES_APP,
        &options,
        "settings_task_sweep",
        "device-combos",
        |s| {
            materialise_config(s)?;
            // 1. The three sources are switched on, so their combos are usable (the fake FFmpeg lists a camera, a microphone and a loopback device)
            for (path, value) in [
                (
                    "DefaultTaskSettings.CaptureSettings.ScreenRecordSystemAudio",
                    json!(true),
                ),
                (
                    "DefaultTaskSettings.CaptureSettings.ScreenRecordMicrophone",
                    json!(true),
                ),
                (
                    "DefaultTaskSettings.CaptureSettings.ScreenRecordCamera",
                    json!(true),
                ),
            ] {
                trigger_job(
                    &mut s.client,
                    "settings.set",
                    json!({ "section": "application", "path": path, "value": value }),
                )?;
            }
            open_window(s, &TASK)?;
            goto_page(s, &TASK, "t-capture-screen-recorder")?;
            // 2. Each combo starts with its "Default" entry; the device FFmpeg lists follows once the listing is done
            for (id, default, device) in [
                (
                    "s-control-tscreenrecordsystemaudiodeviceid",
                    "Default system audio device",
                    // The loopback: a virtual device on macOS, the monitor of the speakers on Linux
                    if cfg!(target_os = "linux") {
                        "speakers.monitor"
                    } else {
                        "BlackHole 2ch"
                    },
                ),
                (
                    "s-control-tscreenrecordmicrophonedeviceid",
                    "Default microphone",
                    "Test Microphone",
                ),
                (
                    "s-control-tscreenrecordcameradeviceid",
                    "Default camera",
                    "Test Camera",
                ),
            ] {
                // Linux reads the cameras from the kernel, which no test can fake: without one the combo is off and says so
                if cfg!(target_os = "linux") && device == "Test Camera" && !Path::new("/dev/video0").exists()
                {
                    reveal(s, &TASK, id)?;
                    let tree = s.client.inspect("task-settings")?;
                    let combo = node(&tree, id).ok_or(format!("no {id}"))?.clone();
                    assert!(combo.to_string().contains("No devices"), "{combo}");
                    continue;
                }
                // The camera of this machine has a name of its own
                let device = if cfg!(target_os = "linux") && device == "Test Camera" {
                    default
                } else {
                    device
                };
                // The first draw asks for the list; wait until the device is among the entries
                let labels = wait_for(Duration::from_secs(20), &format!("{device} in {id}"), || {
                    combo_labels(s, id).ok().filter(|l| l.iter().any(|x| x == device))
                })
                .map_err(|e| format!("{e}: {:?}", combo_labels(s, id)))?;
                assert_eq!(
                    labels.first().map(String::as_str),
                    Some(default),
                    "{id}: Default is not first: {labels:?}"
                );
            }
            // 3. Mouse highlighter options… switches to the page of the highlighter
            reveal(s, &TASK, "s-control-tmousehighlighteroptions")?;
            click(s, "s-control-tmousehighlighteroptions")?;
            wait_for(Duration::from_secs(10), "the mouse highlighter page", || {
                s.client
                    .inspect("task-settings")
                    .ok()
                    .filter(|t| node(t, "s-control-thighlightmode").is_some())
            })?;
            Ok(())
        },
    )
    .unwrap();
}

/// Covers: [S-SET-02][F-UI-19] the OCR language combo lists the languages of the OCR host (the one the OCR window uses), sorted by name;
/// the "unavailable" note of an empty list is not shown
#[test]
fn the_ocr_language_combo_lists_the_ocr_hosts_languages() {
    run_test(
        &OCR_APP,
        &options(),
        "settings_task_sweep",
        "ocr-languages",
        |s| {
            materialise_config(s)?;
            open_window(s, &TASK)?;
            goto_page(s, &TASK, "t-capture-ocr")?;
            // The first draw asks for the languages; they are there one frame later
            let labels = wait_for(Duration::from_secs(20), "the OCR languages", || {
                combo_labels(s, "s-control-tocrlanguage")
                    .ok()
                    .filter(|l| l.len() > 1)
            })?;
            // The languages are sorted by their display name (case-insensitive), as the original lists them
            let mut sorted = labels.clone();
            sorted.sort_by_key(|l| l.to_lowercase());
            assert_eq!(labels, sorted, "the languages are not sorted by name");
            assert!(
                labels.iter().any(|l| l.starts_with("English")),
                "English is not listed: {labels:?}"
            );
            Ok(())
        },
    )
    .unwrap();
}
