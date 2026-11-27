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
