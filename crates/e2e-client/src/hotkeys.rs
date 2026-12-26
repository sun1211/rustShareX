//! Drive the hotkey settings window and read HotkeysConfig.json (`$TS` `settings-hotkeys` helpers).
//!
//! Original: none. Ported from: the local helpers of `$TS apps/desktop/e2e/settings-hotkeys.test.ts` (`openHotkeys`,
//! `addWorkflow`, `savedWorkflows`, `waitSaved`). The window is the egui one, so a `data-testid` becomes an accessibility id.

use crate::harness::{wait_for, when_idle};
use crate::screens::test_ids_in;
use crate::session::Session;
use serde_json::{Value, json};
use std::path::Path;
use std::time::Duration;

/// The viewport of the hotkey settings window.
pub const WINDOW: &str = "hotkey-settings";

/// The five default hotkeys of this OS as registered with it (flow 03, section 5): region, full screen, active window, recording and
/// GIF recording. Ctrl+Option+1..5 on macOS, the Print key elsewhere.
pub const DEFAULTS: [&str; 5] = if cfg!(target_os = "macos") {
    [
        "Control+Alt+1",
        "Control+Alt+2",
        "Control+Alt+3",
        "Control+Alt+4",
        "Control+Alt+5",
    ]
} else {
    [
        "Control+PrintScreen",
        "PrintScreen",
        "Alt+PrintScreen",
        "Shift+PrintScreen",
        "Control+Shift+PrintScreen",
    ]
};

/// Opens the hotkey settings window from the main navigation and waits until its toolbar is drawn.
pub fn open_hotkeys(s: &mut Session) -> Result<(), String> {
    when_idle(&mut s.client)?;
    // A window that is already open just stays
    if !has(s, "s-hotkeys-add") {
        s.client.click_id("s-main-nav-window-hotkey-settings")?;
    }
    wait_for(Duration::from_secs(10), "the hotkey settings window", || {
        has(s, "s-hotkeys-add").then_some(())
    })
}

/// The accessibility tree of the hotkey window (an empty object when it is closed).
pub fn tree(s: &mut Session) -> Value {
    s.client.inspect(WINDOW).unwrap_or_else(|_| json!({"nodes": []}))
}

/// Whether the window draws the widget.
pub fn has(s: &mut Session, id: &str) -> bool {
    let tree = tree(s);
    test_ids_in(&tree).iter().any(|i| i == id)
}

/// The node of a widget in the window.
pub fn node(s: &mut Session, id: &str) -> Option<Value> {
    tree(s)["nodes"]
        .as_array()?
        .iter()
        .find(|n| n["id"].as_str() == Some(id))
        .cloned()
}

/// The label of a widget in the window ("" when it is not drawn).
pub fn label(s: &mut Session, id: &str) -> String {
    node(s, id)
        .and_then(|n| n["label"].as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// Whether a widget is drawn and enabled.
pub fn enabled(s: &mut Session, id: &str) -> bool {
    node(s, id).is_some_and(|n| n["enabled"].as_bool().unwrap_or(false))
}

/// The status of a row: `registered`, `failed` or `not-configured` (`$TS` `data-status`).
pub fn status_of(s: &mut Session, row: usize) -> String {
    let text = node(s, &format!("s-hotkeys-status-{row}"))
        .and_then(|n| n["value"].as_str().map(str::to_owned))
        .unwrap_or_default();
    // The window shows the English status text; the `$TS` data attribute is its kebab-case form
    match text.as_str() {
        "Registered" => "registered",
        "Registration failed" => "failed",
        "Not configured" => "not-configured",
        _ => "",
    }
    .to_owned()
}

/// How many rows the list draws.
pub fn row_count(s: &mut Session) -> usize {
    let tree = tree(s);
    test_ids_in(&tree)
        .iter()
        .filter(|i| i.starts_with("s-hotkeys-row-"))
        .count()
}

/// Clicks a widget of the window and waits for the app to settle.
pub fn click(s: &mut Session, id: &str) -> Result<(), String> {
    s.client
        .call("ui.clickId", json!({ "id": id, "viewport": WINDOW }))?;
    s.client.settle(Duration::from_secs(5))
}

/// Presses one key (an egui key name) with modifiers (`ctrl`, `shift`, `alt`, `mac_cmd`) in the window.
pub fn press(s: &mut Session, key: &str, modifiers: &[&str]) -> Result<(), String> {
    s.client.call(
        "ui.key",
        json!({ "key": key, "modifiers": modifiers, "viewport": WINDOW }),
    )?;
    s.client.settle(Duration::from_secs(5))
}

/// Waits until the window draws `rows` rows.
pub fn wait_rows(s: &mut Session, rows: usize) -> Result<(), String> {
    wait_for(Duration::from_secs(10), &format!("{rows} rows"), || {
        (row_count(s) == rows).then_some(())
    })
    .map_err(|e| {
        format!(
            "{e} (the window has {} {:?})",
            row_count(s),
            test_ids_in(&tree(s))
        )
    })
}

/// Resets the list to the defaults through Reset… and its confirmation, and waits for the five default rows.
pub fn reset_to_defaults(s: &mut Session) -> Result<(), String> {
    click(s, "s-hotkeys-reset")?;
    click(s, "s-hotkeys-reset-confirm")?;
    wait_rows(s, DEFAULTS.len())
}

/// Picks `job` of `category` in the job menu of a row.
pub fn pick_job(s: &mut Session, row: usize, category: &str, job: &str) -> Result<(), String> {
    click(s, &format!("s-hotkeys-job-{row}"))?;
    click(s, &format!("s-hotkeys-category-{category}"))?;
    // The ids of the accessibility tree are lower case
    click(s, &format!("s-hotkeys-pick-{}", job.to_lowercase()))
}

/// Adds a workflow, picks `job` from `category`, and returns its row index.
pub fn add_workflow(s: &mut Session, category: &str, job: &str) -> Result<usize, String> {
    // 1. The new row is appended after the existing ones
    let index = row_count(s);
    click(s, "s-hotkeys-add")?;
    wait_rows(s, index + 1)?;
    // 2. Pick the job and wait until the list on disk has it
    pick_job(s, index, category, job)?;
    wait_saved(s, &format!("{job} saved"), |list| {
        list.get(index).is_some_and(|w| w["TaskSettings"]["Job"] == job)
    })?;
    Ok(index)
}

/// The workflows of HotkeysConfig.json (`None` while it is not saved).
pub fn saved_workflows(personal: &Path) -> Option<Vec<Value>> {
    let text = std::fs::read_to_string(personal.join("HotkeysConfig.json")).ok()?;
    let doc: Value = serde_json::from_str(&text).ok()?;
    doc["Hotkeys"].as_array().cloned()
}

/// Waits until the saved workflow list satisfies `check`.
pub fn wait_saved(s: &mut Session, label: &str, check: impl Fn(&[Value]) -> bool) -> Result<(), String> {
    wait_for(Duration::from_secs(15), label, || {
        saved_workflows(&s.personal_folder)
            .filter(|list| check(list))
            .map(|_| ())
    })
}

/// Waits until the OS fake has `accelerator` registered.
pub fn wait_registered(s: &mut Session, accelerator: &str) -> Result<(), String> {
    wait_for(
        Duration::from_secs(10),
        &format!("{accelerator} registered"),
        || {
            crate::pipeline::accelerators_of(&mut s.client)
                .ok()
                .filter(|list| list.iter().any(|a| a == accelerator))
                .map(|_| ())
        },
    )
}
