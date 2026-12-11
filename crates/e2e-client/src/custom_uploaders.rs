//! The custom uploader settings window in the E2E suites (`$TS` `settingsPage(app, "custom-uploader-settings", "s-cu-01")` and
//! `patchSettings(app, "uploaders", { customUploadersList, … })`): seed the library, open the window from the main navigation,
//! and read and drive its controls by accessibility id (screen S-CU-01 and its overlay S-CU-01a).
//!
//! The window is the viewport `custom-uploader-settings`; its widgets carry `s-cu-01-…` ids and the URL syntax overlay `s-cu-01a-…`.
//! The `$TS` test ids map one to one (`cu-item-0` is `s-cu-01-item-0`, `cu-export-all` is `s-cu-01-export-all`).

use crate::client::Client;
use crate::destinations::{node, patch_uploaders, text_of};
use crate::harness::wait_for;
use serde_json::{Value, json};
use std::path::Path;
use std::time::Duration;

/// The viewport name of the custom uploader settings window.
pub const VIEWPORT: &str = "custom-uploader-settings";

/// The main navigation entry that opens the window (`$TS` `nav-button-window:custom-uploader-settings`).
pub const MAIN_NAV: &str = "s-main-nav-window-custom-uploader-settings";

/// The OS title of the window.
pub const TITLE: &str = "ShareX - Custom uploader settings";

/// The root id of the window.
pub const ROOT: &str = "s-cu-01";

/// The root id of the URL syntax overlay.
pub const OVERLAY: &str = "s-cu-01a";

/// The five members of the uploaders document that hold the active uploader of a destination type.
const SELECTED: [&str; 5] = [
    "CustomImageUploaderSelected",
    "CustomTextUploaderSelected",
    "CustomFileUploaderSelected",
    "CustomURLShortenerSelected",
    "CustomURLSharingServiceSelected",
];

/// The id of a control of the window (`item-0` is `s-cu-01-item-0`).
pub fn id(name: &str) -> String {
    format!("{ROOT}-{name}")
}

/// The id of a control of the URL syntax overlay (`close` is `s-cu-01a-close`).
pub fn overlay_id(name: &str) -> String {
    format!("{OVERLAY}-{name}")
}

/// The accessibility tree of the window.
pub fn tree(client: &mut Client) -> Result<Value, String> {
    client.inspect(VIEWPORT)
}

/// Polls the window until the node `id` exists (Playwright `locator.waitFor`), and returns the tree that holds it.
pub fn wait_node(client: &mut Client, id: &str) -> Result<Value, String> {
    wait_for(Duration::from_secs(15), &format!("node {id}"), || {
        let tree = client.inspect(VIEWPORT).ok()?;
        // The node is there: hand the tree back for the caller to read
        node(&tree, id).is_some().then_some(tree)
    })
}

/// Polls the window until the node `id` is gone (`locator.waitFor({ state: "detached" })`).
pub fn wait_no_node(client: &mut Client, id: &str) -> Result<(), String> {
    wait_for(Duration::from_secs(15), &format!("no node {id}"), || {
        let tree = client.inspect(VIEWPORT).ok()?;
        node(&tree, id).is_none().then_some(())
    })
}

/// Clicks the widget `id` (scrolled into view first) and waits for the app to settle.
pub fn click(client: &mut Client, id: &str) -> Result<(), String> {
    client.call("ui.clickId", json!({ "id": id, "viewport": VIEWPORT }))?;
    client.settle(Duration::from_secs(5))
}

/// Replaces the text of the field `id`: focus, select all, type (Playwright `locator.fill`).
pub fn fill(client: &mut Client, id: &str, text: &str) -> Result<(), String> {
    crate::editor::fill(client, VIEWPORT, id, text)
}

/// Right-clicks the middle of the widget `id` (Playwright `locator.click({ button: "right" })`).
pub fn right_click(client: &mut Client, id: &str) -> Result<(), String> {
    let (x, y) = crate::main_window::center_of(&tree(client)?, id)?;
    client.call(
        "ui.click",
        json!({ "x": x, "y": y, "button": "right", "viewport": VIEWPORT }),
    )?;
    client.settle(Duration::from_secs(5))
}

/// Opens the select `select_id` and picks its option number `index` (Playwright `selectOption`): the options are drawn one
/// frame after the click, so the row is awaited before it is clicked.
pub fn pick(client: &mut Client, select_id: &str, index: usize) -> Result<(), String> {
    click(client, select_id)?;
    let option = format!("{select_id}-opt-{index}");
    wait_node(client, &option)?;
    click(client, &option)
}

/// The text the node `id` shows now: its value, else its label (`$TS` `innerText` / `inputValue`).
pub fn text(client: &mut Client, id: &str) -> Result<String, String> {
    let tree = tree(client)?;
    text_of(&tree, id).ok_or_else(|| format!("no node `{id}`"))
}

/// Polls the window until the text of the node `id` is accepted by `accept`, and returns that text; a timeout names the last
/// text the node showed (`what` says what was waited for).
pub fn wait_text_with(
    client: &mut Client,
    id: &str,
    what: &str,
    accept: impl Fn(&str) -> bool,
) -> Result<String, String> {
    let mut last = String::from("no node");
    wait_for(Duration::from_secs(15), &format!("{id} {what}"), || {
        let tree = client.inspect(VIEWPORT).ok()?;
        // The node's text so far, kept for the failure message
        last = text_of(&tree, id).unwrap_or_else(|| "no node".to_owned());
        accept(&last).then(|| last.clone())
    })
    .map_err(|e| format!("{e} (last: {last:?})"))
}

/// Polls the window until the node `id` shows exactly `want`, and fails with the last text it showed.
pub fn wait_text(client: &mut Client, id: &str, want: &str) -> Result<(), String> {
    wait_text_with(client, id, &format!("= {want:?}"), |t| t == want).map(|_| ())
}

/// The line of the status bar (`$TS` `statusOf`).
pub fn status(client: &mut Client) -> Result<String, String> {
    text(client, &id("status"))
}

/// Polls the window until the status bar says exactly `want`.
pub fn wait_status(client: &mut Client, want: &str) -> Result<(), String> {
    wait_text(client, &id("status"), want)
}

/// Replaces the library before the window opens (`$TS` `seedLibrary`): the list, and the first uploader active for every type.
/// The items are the document's own members (`Name`, `RequestURL`, …).
pub fn seed_library(client: &mut Client, items: &[Value]) -> Result<(), String> {
    let mut patch = serde_json::Map::new();
    patch.insert("CustomUploadersList".to_owned(), Value::Array(items.to_vec()));
    // Every destination type starts at the first uploader
    for member in SELECTED {
        patch.insert(member.to_owned(), json!(0));
    }
    patch_uploaders(client, &Value::Object(patch))
}

/// Opens the window from the main navigation and waits until its root is drawn (`$TS` `openCustomUploaders`).
///
/// The window keeps its own state (search text, tab, dialog) when it is closed and opened again, so a test that failed half-way
/// would hand its leftovers to the next one: every dialog is closed, the search is emptied and the Overview tab is chosen.
pub fn open_window(client: &mut Client) -> Result<Value, String> {
    client.settle(Duration::from_secs(15))?;
    client.click_id(MAIN_NAV)?;
    let mut page = wait_node(client, ROOT)?;
    // 1. A dialog left open is answered with its closing button
    for closer in ["clear-no", "secrets-cancel", "text-test-cancel", "result-close"] {
        // Only a dialog that is there has a button to press
        if node(&page, &id(closer)).is_some() {
            click(client, &id(closer))?;
            page = tree(client)?;
        }
    }
    // The URL syntax overlay has its own Close
    if node(&page, OVERLAY).is_some() {
        click(client, &overlay_id("close"))?;
        page = tree(client)?;
    }
    // 2. A search text left in the box hides uploaders
    if text_of(&page, &id("search")).is_some_and(|t| !t.is_empty()) {
        fill(client, &id("search"), "")?;
        page = tree(client)?;
    }
    // 3. The editor starts on its Overview tab (the tabs exist while an uploader is on show)
    if node(&page, &id("tab-overview")).is_some() {
        click(client, &id("tab-overview"))?;
        page = tree(client)?;
    }
    Ok(page)
}

/// The title and the size of the window as the OS reports them (`window.state` of the viewport): `{title, width, height}`.
pub fn window_state(client: &mut Client) -> Result<Value, String> {
    client.call("window.state", json!({ "viewport": VIEWPORT }))
}

/// The text of `UploadersConfig.json` once the host saved it, empty before (`$TS` `uploadersFile`).
pub fn uploaders_file(personal_folder: &Path) -> String {
    std::fs::read_to_string(personal_folder.join("UploadersConfig.json")).unwrap_or_default()
}

/// The `CustomUploadersList` of the saved `UploadersConfig.json`, `None` until the host saved it.
pub fn saved_list(personal_folder: &Path) -> Option<Vec<Value>> {
    let file: Value = serde_json::from_str(&uploaders_file(personal_folder)).ok()?;
    file["CustomUploadersList"].as_array().cloned()
}

/// Polls until the saved `UploadersConfig.json` holds every text of `needles` (`$TS` `waitFor(() => uploadersFile().includes(…))`);
/// a timeout names the texts and the list it saw.
pub fn wait_saved(personal_folder: &Path, needles: &[&str]) -> Result<(), String> {
    let label = format!("{needles:?} in UploadersConfig.json");
    wait_for(Duration::from_secs(15), &label, || {
        let text = uploaders_file(personal_folder);
        // Every text must be in the file at once
        needles.iter().all(|n| text.contains(n)).then_some(())
    })
    .map_err(|e| {
        format!(
            "{e}; its CustomUploadersList is {:?}",
            saved_list(personal_folder)
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A control id is the root, a dash and the `$TS` name without its `cu-` prefix.
    #[test]
    fn ids_are_the_root_and_the_name() {
        assert_eq!(id("item-0"), "s-cu-01-item-0");
        assert_eq!(id("export-all"), "s-cu-01-export-all");
        assert_eq!(overlay_id("close"), "s-cu-01a-close");
    }

    /// A saved list is read from the file; no file and a broken file have no list.
    #[test]
    fn saved_list_reads_the_list_of_the_file() {
        let folder = std::env::temp_dir().join(format!("sx-e2e-cu-helper-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a temp folder");
        // No file yet
        assert_eq!(saved_list(&folder), None);
        // A file with two uploaders
        std::fs::write(
            folder.join("UploadersConfig.json"),
            r#"{"CustomUploadersList":[{"Name":"a"},{"Name":"b"}]}"#,
        )
        .expect("the file");
        assert_eq!(
            saved_list(&folder).map(|l| l.len()),
            Some(2),
            "the two uploaders of the file"
        );
        // A file that is no JSON has no list
        std::fs::write(folder.join("UploadersConfig.json"), "{").expect("the file");
        assert_eq!(saved_list(&folder), None);
        let _ = std::fs::remove_dir_all(&folder);
    }
}
