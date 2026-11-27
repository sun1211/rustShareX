//! The default task settings sweep of `$TS` `settings-task-sweep.test.ts` (B-21, card R5-21): every page of the default
//! task settings window is opened, each control's state is compared with the page model, every editable control is
//! changed, saved and put back (`settings_sweep.rs`).
//!
//! The navigation selects the first leaf when a parent row is clicked, so a parent page (General, Image, Capture, Upload,
//! Tools) cannot be opened in the Rust window; those five cases are ignored with their owner step.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::harness::{read_application_config, wait_for};
use sx_e2e_client::session::{FileSession, SessionOptions, run_test};
use sx_feature_workflows::task::pages::{Mode, pages};

#[path = "settings_sweep.rs"]
mod settings_sweep;
use settings_sweep::{TASK, goto_page, materialise_config, node, open_window, reveal, sweep_page};

static APP: FileSession = OnceLock::new();

/// The app launch of this file.
fn options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        ..SessionOptions::default()
    }
}

/// One sweep test per leaf page of the default task settings window.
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
                // A leaf page: no other page names it as its parent
                assert!(
                    !all.iter().any(|p| p.parent == Some(page.id)),
                    "{} is a parent page",
                    $page
                );
                // 2. The sweep finds no difference from the model and every change saves and reverts
                let report = sweep_page(s, &TASK, page)?;
                assert!(report.problems.is_empty(), "{:#?}", report);
                Ok(())
            })
            .unwrap();
        }
    };
}

/// One ignored case per parent page.
macro_rules! parent_sweep {
    ($name:ident) => {
        /// Covers: [P3-32][S-SET-02][F-UI-19] every control's state, and every change saves to DefaultTaskSettings and reverts
        #[test]
        #[ignore = "the ui-kit navigation selects the first leaf of a parent row, so the parent page cannot be opened: B-17 follow-up (R5-14 task settings window)"]
        fn $name() {
            panic!("not ported yet: see the ignore reason");
        }
    };
}

parent_sweep!(page_t_general);
page_sweep!(page_t_general_notifications, "t-general-notifications");
parent_sweep!(page_t_image);
page_sweep!(page_t_image_effects, "t-image-effects");
page_sweep!(page_t_image_thumbnail, "t-image-thumbnail");
parent_sweep!(page_t_capture);
page_sweep!(page_t_capture_region, "t-capture-region");
page_sweep!(page_t_capture_screen_recorder, "t-capture-screen-recorder");
page_sweep!(page_t_capture_ocr, "t-capture-ocr");
parent_sweep!(page_t_upload);
page_sweep!(page_t_upload_file_naming, "t-upload-file-naming");
page_sweep!(page_t_upload_clipboard, "t-upload-clipboard");
page_sweep!(page_t_upload_filters, "t-upload-filters");
parent_sweep!(page_t_tools);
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

/// Covers: [S-SET-02][F-UI-19] Notifications: toast options follow the toast switch; Browse… fills a custom sound path
#[test]
#[ignore = "needs a native file dialog answer hook for Browse… (R5-14 gap): B-19 follow-up"]
fn notifications_toast_options_follow_the_toast_switch_browse_fills_a_custom_sound_path() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-SET-02][F-UI-19] Capture: preconfigured region boxes save as a rectangle; the shadow options are Windows-only
#[test]
#[ignore = "the region editor is still the 'not available yet' placeholder: B-17 follow-up (R5-14 task settings custom editors)"]
fn capture_preconfigured_region_boxes_save_as_a_rectangle_the_shadow_options_are_windows_only() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-SET-02][F-UI-19] Screen recorder: device combos list Default first; Mouse highlighter options… opens its page
#[test]
#[ignore = "the recorder device combos need the device catalog: B-36 (screen recorder devices)"]
fn screen_recorder_device_combos_list_default_first_mouse_highlighter_options_opens_its_page() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-SET-02][F-UI-19] OCR language and time zone are combos
#[test]
#[ignore = "the OCR language and time zone editors are still placeholders: B-42 (OCR languages) and B-17 follow-up"]
fn ocr_language_and_time_zone_are_combos() {
    panic!("not ported yet: see the ignore reason");
}
