//! The Capture ▸ Window and Capture ▸ Monitor menu items start the capture commands (they ran nothing before B-11).
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::json;
use sx_feature_main_window::ui::menu_intents;
use sx_menu_model::MenuAction;
use sx_shell::intents::Intent;

/// The one command a menu action runs, as `(id, params)`.
fn command_of(action: &MenuAction) -> (String, serde_json::Value) {
    let intents = menu_intents(action);
    // Exactly one command request, nothing else.
    match intents.as_slice() {
        [Intent::Run(request)] => (request.id.clone(), request.params.clone()),
        other => panic!("expected one command, got {}", other.len()),
    }
}

/// Covers: [F-CAP-01] [F-UI-02]
#[test]
fn a_picked_window_and_a_picked_monitor_start_their_capture_commands() {
    // 1. A window from the menu list is captured by its id, hiding the main window.
    let (id, params) = command_of(&MenuAction::CaptureWindow {
        window_id: "w7".to_owned(),
    });
    assert_eq!(id, "capture.window");
    assert_eq!(params, json!({ "windowId": "w7", "autoHideForm": true }));
    // 2. A monitor is captured by its index.
    let (id, params) = command_of(&MenuAction::CaptureMonitor { index: 1 });
    assert_eq!(id, "capture.monitor");
    assert_eq!(params, json!({ "monitorIndex": 1, "autoHideForm": true }));
}

/// Covers: [S-SET-02][S-SET-03] each settings window row opens its own window; a workflow row names the workflow first
#[test]
fn each_settings_window_row_opens_its_own_window() {
    use sx_menu_model::SettingsWindow;
    use sx_shell::kinds::ViewportKind;
    // 1. The window kind follows the row
    for (window, kind) in [
        (SettingsWindow::ApplicationSettings, ViewportKind::Settings),
        (SettingsWindow::TaskSettings, ViewportKind::TaskSettings),
        (SettingsWindow::HotkeySettings, ViewportKind::HotkeySettings),
    ] {
        let intents = menu_intents(&MenuAction::OpenWindow {
            window,
            workflow: None,
        });
        assert!(
            matches!(intents.last(), Some(Intent::OpenViewport(k)) if *k == kind),
            "{window:?}"
        );
    }
    // 2. Task settings of workflow 2 select it before the window opens
    let intents = menu_intents(&MenuAction::OpenWindow {
        window: SettingsWindow::TaskSettings,
        workflow: Some(2),
    });
    // The first intent selects the workflow, the second opens the window
    match intents.as_slice() {
        [
            Intent::Run(request),
            Intent::OpenViewport(ViewportKind::TaskSettings),
        ] => {
            assert_eq!(request.id, "workflows.edit_task");
            assert_eq!(request.params, json!({ "index": 2 }));
        }
        other => panic!("unexpected intents ({})", other.len()),
    }
}

/// Covers: [S-SHELL-04] a recent item's Copy and Open run `recent.copy` and `recent.open` with the tray position
#[test]
fn a_recent_item_copy_and_open_run_their_commands_with_the_position() {
    // 1. Copy is the first of the two entries
    let (id, params) = command_of(&MenuAction::Recent {
        index: 2,
        open: false,
    });
    assert_eq!((id.as_str(), params), ("recent.copy", json!({ "index": 2 })));
    // 2. Open is the second
    let (id, params) = command_of(&MenuAction::Recent { index: 0, open: true });
    assert_eq!((id.as_str(), params), ("recent.open", json!({ "index": 0 })));
}
