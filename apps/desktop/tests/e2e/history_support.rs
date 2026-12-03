//! What the history suites share (`$TS` `support/history-fixture.ts` and the history helpers of `support/harness.ts`):
//! rows seeded into the real `History.db` of the running app, the files they point at, and the drivers of the two
//! history windows (`history`, `image-history`) through the control channel.
//!
//! The database is the real SQLite file of the personal folder: the test opens a second connection to it, writes the rows
//! before a window opens and reads them back after an action, so every check is against the file and not against what a
//! window claims. A window refreshes when it opens, so rows are always written before the window is asked for.
#![allow(dead_code, clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::Duration;
use sx_e2e_client::harness::{trigger_job, wait_for};
use sx_e2e_client::history_fixture::solid_png;
use sx_e2e_client::main_window::{center_of, node_in};
use sx_e2e_client::pipeline::{ShellCall, read_clipboard, shell_log};
use sx_e2e_client::session::Session;
use sx_platform::history_db::{HistoryDb, HistoryFilter, HistoryItem, HistoryRecord};
use sx_platform::native::shell::history_db::NativeHistoryDb;

/// What a fixture file holds.
#[derive(Clone, Copy)]
pub enum Content {
    /// A 64 x 48 picture.
    Png,
    /// Stand-in bytes of a GIF.
    Gif,
    /// Stand-in bytes of a video.
    Mp4,
    /// The text `Text of <name>`.
    Text,
    /// Six plain bytes.
    Bytes,
    /// No file: the row keeps a path to nothing.
    Missing,
}

/// The folder of the files a row points at: `<personal folder>/files`.
pub fn files_dir(s: &Session) -> PathBuf {
    s.personal_folder.join("files")
}

/// Writes `<personal folder>/files/<name>` as `content` says and returns its path.
pub fn write_file(s: &Session, name: &str, content: Content) -> PathBuf {
    let path = files_dir(s).join(name);
    std::fs::create_dir_all(files_dir(s)).expect("the files folder");
    // Each kind of content has its own bytes; a missing file is only a path
    let bytes: Option<Vec<u8>> = match content {
        Content::Png => Some(solid_png(64, 48, [40, 120, 220, 255]).expect("a png")),
        Content::Gif => Some(b"gif".to_vec()),
        Content::Mp4 => Some(b"mp4".to_vec()),
        Content::Text => Some(format!("Text of {name}\n").into_bytes()),
        Content::Bytes => Some(vec![0, 1, 2, 3, 4, 5]),
        Content::Missing => None,
    };
    // Only a row with a file gets one on disk
    if let Some(bytes) = bytes {
        std::fs::write(&path, bytes).expect("the fixture file");
    }
    path
}

/// A row with a name, a file and a time; the other fields are empty and set with struct update syntax.
pub fn item(name: &str, path: &Path, date: &str, kind: &str) -> HistoryItem {
    HistoryItem {
        file_name: name.to_owned(),
        file_path: path.to_string_lossy().into_owned(),
        date_time: date.to_owned(),
        item_type: kind.to_owned(),
        ..HistoryItem::default()
    }
}

/// A tag without a value, as the favourite is stored.
pub fn favorite() -> std::collections::BTreeMap<String, Option<String>> {
    std::collections::BTreeMap::from([("Favorite".to_owned(), None)])
}

/// Tags with values (`WindowTitle`, `ProcessName`, the custom `Tag`).
pub fn tags(pairs: &[(&str, &str)]) -> std::collections::BTreeMap<String, Option<String>> {
    pairs
        .iter()
        .map(|(key, value)| ((*key).to_owned(), Some((*value).to_owned())))
        .collect()
}

/// The database file of the running app, opened as a second connection.
pub fn db(s: &Session) -> NativeHistoryDb {
    NativeHistoryDb::open(&s.personal_folder.join("History.db")).expect("the history database opens")
}

/// Every stored row, newest first.
pub fn stored(s: &Session) -> Vec<HistoryRecord> {
    db(s).query(&HistoryFilter::default()).expect("the rows")
}

/// Removes the fixture files of an earlier test; a test calls it before it writes its own files.
pub fn clear_files(s: &Session) {
    // A missing folder is already clean
    let _ = std::fs::remove_dir_all(files_dir(s));
}

/// Empties the table, then writes `items` in order; returns their ids (increasing). The files stay as they are.
pub fn reseed(s: &Session, items: &[HistoryItem]) -> Vec<i64> {
    let database = db(s);
    // The rows of an earlier test go
    let old: Vec<i64> = stored(s).iter().map(|r| r.id).collect();
    database.delete(&old).expect("the old rows go");
    // One insert per row, so the ids follow the list
    items
        .iter()
        .map(|i| database.add(i).expect("a row is added"))
        .collect()
}

/// The index of the row (or tile) that shows `name`, as its node id with `prefix`.
pub fn node_named(tree: &Value, prefix: &str, name: &str) -> Result<String, String> {
    // The first node of the prefix whose label is the name
    tree["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|n| {
            n["id"]
                .as_str()
                .is_some_and(|id| id.starts_with(prefix) && id[prefix.len()..].parse::<usize>().is_ok())
                && n["label"].as_str() == Some(name)
        })
        .and_then(|n| n["id"].as_str().map(str::to_owned))
        .ok_or_else(|| format!("no row named `{name}`"))
}

/// Opens a history window through its job and waits until it draws its search box.
pub fn open(s: &mut Session, image: bool) -> Result<Value, String> {
    // The app is idle before the job, so nothing else is opening a window
    settle(s)?;
    // The two windows have their own job and viewport
    let (job, viewport) = if image {
        ("OpenImageHistory", "image-history")
    } else {
        ("OpenHistory", "history")
    };
    // A window an earlier test left open closes first, so this one starts as a new window (`$TS` `reset()` does the same)
    trigger_job(
        &mut s.client,
        "history.open_window",
        json!({ "image": image, "open": false }),
    )?;
    wait_for(Duration::from_secs(10), "the old window closes", || {
        s.client.inspect(viewport).is_err().then_some(())
    })?;
    // The job is what the tray and the hotkeys run
    trigger_job(&mut s.client, "jobs.run", json!({ "job": job }))?;
    // The window is open once its search box is drawn
    wait_node(s, viewport, "s-hist-search")
}

/// Polls `viewport` until a tree satisfies `ready`, then returns it.
pub fn wait_tree(
    s: &mut Session,
    viewport: &str,
    label: &str,
    ready: impl Fn(&Value) -> bool,
) -> Result<Value, String> {
    wait_for(Duration::from_secs(10), label, || {
        let tree = s.client.inspect(viewport).ok()?;
        ready(&tree).then_some(tree)
    })
}

/// Waits until the node `id` exists in `viewport`.
pub fn wait_node(s: &mut Session, viewport: &str, id: &str) -> Result<Value, String> {
    wait_tree(s, viewport, &format!("node {id}"), |t| node_in(t, id).is_some())
}

/// Waits until the node `id` is gone from `viewport`.
pub fn wait_gone(s: &mut Session, viewport: &str, id: &str) -> Result<Value, String> {
    wait_tree(s, viewport, &format!("no node {id}"), |t| {
        node_in(t, id).is_none()
    })
}

/// The labels of the rows (or tiles) on screen, in list order. `prefix` is `s-hist-row-` or `s-hist-tile-`.
pub fn names(tree: &Value, prefix: &str) -> Vec<String> {
    // Each node of the prefix with its index and label
    let mut found: Vec<(usize, String)> = tree["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|n| {
            let index = n["id"].as_str()?.strip_prefix(prefix)?.parse::<usize>().ok()?;
            Some((index, n["label"].as_str().unwrap_or("").to_owned()))
        })
        .collect();
    // The index gives the on-screen order
    found.sort();
    found.into_iter().map(|(_, name)| name).collect()
}

/// The row with this index.
pub fn row_id(index: usize) -> String {
    format!("s-hist-row-{index}")
}

/// Waits until the list shows exactly these names, in this order.
pub fn expect_rows(s: &mut Session, viewport: &str, prefix: &str, want: &[&str]) -> Result<Value, String> {
    // The last list seen goes into the failure text
    let mut last = Vec::new();
    // Poll until the list is exactly the wanted one
    wait_for(Duration::from_secs(10), &format!("rows {want:?}"), || {
        let tree = s.client.inspect(viewport).ok()?;
        last = names(&tree, prefix);
        (last == want).then_some(tree)
    })
    .map_err(|e| format!("{e}; the list shows {last:?}"))
}

/// Waits until the app is idle. The tool windows the history opens (viewer, pin, editor, analyze) never idle (they keep
/// repainting, a gap that is not the history's), so a busy report that names only those windows counts as idle.
pub fn settle(s: &mut Session) -> Result<(), String> {
    match s.client.settle(Duration::from_secs(5)) {
        Err(e) if only_picture_windows_busy(&e) => Ok(()),
        other => other,
    }
}

/// Whether a `settle timed out; still busy: ui (viewer pin)` report names no jobs and only tool windows.
fn only_picture_windows_busy(error: &str) -> bool {
    // The report lists `jobs` and `ui (<windows>)`; anything but the second kind is a real busy state
    let Some(windows) = error
        .split_once("still busy: ui (")
        .and_then(|(_, rest)| rest.strip_suffix(')'))
    else {
        // Any other kind of busy state is real
        return false;
    };
    windows
        .split(' ')
        .all(|w| ["viewer", "pin", "editor", "analyze-image"].contains(&w))
}

/// Clicks the middle of a node with `button` and `modifiers` held, then settles.
pub fn click(
    s: &mut Session,
    viewport: &str,
    id: &str,
    button: &str,
    modifiers: &[&str],
) -> Result<(), String> {
    let (x, y) = center_of(&s.client.inspect(viewport)?, id)?;
    s.client.call(
        "ui.click",
        json!({ "x": x, "y": y, "button": button, "modifiers": modifiers, "viewport": viewport }),
    )?;
    settle(s)
}

/// Double-clicks the middle of a node; the pointer first rests so egui does not count a triple click.
pub fn double_click(s: &mut Session, viewport: &str, id: &str) -> Result<(), String> {
    std::thread::sleep(Duration::from_millis(700));
    let (x, y) = center_of(&s.client.inspect(viewport)?, id)?;
    s.client.call(
        "ui.click",
        json!({ "x": x, "y": y, "button": "left", "double": true, "viewport": viewport }),
    )?;
    settle(s)
}

/// A plain left click on the node.
pub fn press(s: &mut Session, viewport: &str, id: &str) -> Result<(), String> {
    click(s, viewport, id, "left", &[])
}

/// Replaces the text of a field: click, select everything, type (or delete).
pub fn fill(s: &mut Session, viewport: &str, id: &str, text: &str) -> Result<(), String> {
    press(s, viewport, id)?;
    // Select everything so the typed text replaces the old one
    s.client.call(
        "ui.key",
        json!({ "key": "A", "modifiers": ["command", "ctrl"], "viewport": viewport }),
    )?;
    // An empty text deletes the selection
    if text.is_empty() {
        s.client
            .call("ui.key", json!({ "key": "Backspace", "viewport": viewport }))?;
    } else {
        s.client
            .call("ui.text", json!({ "text": text, "viewport": viewport }))?;
    }
    settle(s)
}

/// Presses a key with modifiers in a window, then settles.
pub fn key(s: &mut Session, viewport: &str, key: &str, modifiers: &[&str]) -> Result<(), String> {
    s.client.call(
        "ui.key",
        json!({ "key": key, "modifiers": modifiers, "viewport": viewport }),
    )?;
    settle(s)
}

/// How many nodes carry this id.
pub fn count(tree: &Value, id: &str) -> usize {
    tree["nodes"].as_array().map_or(0, |nodes| {
        nodes.iter().filter(|n| n["id"].as_str() == Some(id)).count()
    })
}

/// The text of every label and text run of a tree.
pub fn texts(tree: &Value) -> Vec<String> {
    sx_e2e_client::screens::texts_in(tree)
}

/// The text a field or label node shows.
pub fn value_of(tree: &Value, id: &str) -> Option<String> {
    node_in(tree, id).and_then(|n| n["value"].as_str().map(str::to_owned))
}

/// Whether a row (or tile) node is selected.
pub fn selected(tree: &Value, id: &str) -> bool {
    node_in(tree, id).is_some_and(|n| n["selected"] == true)
}

/// Whether a node is enabled.
pub fn enabled(tree: &Value, id: &str) -> Option<bool> {
    node_in(tree, id).and_then(|n| n["enabled"].as_bool())
}

/// The ids of the entries of the open item menu, top to bottom: `s-hist-act-<name>` as `<name>`, and the two list entries
/// `s-hist-menu-open` and `s-hist-menu-copy` as `menu-open` and `menu-copy` (the original's submenus).
pub fn menu_entries(tree: &Value) -> Vec<String> {
    // Each menu node with its top edge
    let mut entries: Vec<(f64, String)> = tree["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|n| {
            let id = n["id"].as_str()?;
            // The two list entries and the actions have different prefixes
            let name = match id {
                "s-hist-menu-open" | "s-hist-menu-copy" => id.strip_prefix("s-hist-")?,
                _ => id.strip_prefix("s-hist-act-")?,
            };
            Some((n["bounds"][1].as_f64()?, name.to_owned()))
        })
        .collect();
    // Top to bottom is the order the user reads
    entries.sort_by(|a, b| a.0.total_cmp(&b.0));
    entries.into_iter().map(|e| e.1).collect()
}

/// The list an entry lives in: `open` or `copy`, none for a top-level entry (Open image stays on top).
fn list_of(entry: &str) -> Option<&'static str> {
    // The Copy entries all start with `copy`, the Open ones with `open` (except the image window's Open image)
    if entry.starts_with("copy") {
        Some("copy")
    } else if entry.starts_with("open") && entry != "openimage" {
        Some("open")
    } else {
        None
    }
}

/// Closes an open item menu with Escape; nothing happens when none is open.
pub fn close_menu(s: &mut Session, viewport: &str) -> Result<(), String> {
    s.client.call(
        "ui.key",
        json!({ "key": "Escape", "modifiers": [], "viewport": viewport }),
    )?;
    settle(s)
}

/// Waits until the viewer window shows the file `name`: its status line (`3 / 4  |  name  |  64 × 48`) names it. (The viewer does not publish
/// its root id `s-view-01` yet, so the file it shows is the proof that the right window opened.)
pub fn wait_viewer(s: &mut Session, name: &str) -> Result<Value, String> {
    wait_tree(s, "viewer", &format!("the viewer on {name}"), |t| {
        node_in(t, "viewer-status")
            .and_then(|n| n["label"].as_str())
            .is_some_and(|label| label.contains(name))
    })
}

/// Closes the viewer with Escape, as a user does, and waits until its window is gone; it never idles while it is open, so a
/// test that opened it closes it before the next step.
pub fn close_viewer(s: &mut Session) -> Result<(), String> {
    s.client.call(
        "ui.key",
        json!({ "key": "Escape", "modifiers": [], "viewport": "viewer" }),
    )?;
    wait_for(Duration::from_secs(10), "the viewer closes", || {
        s.client.inspect("viewer").is_err().then_some(())
    })
}

/// Right-clicks a row and waits for the menu; the top-level entries. A menu left open by an earlier step closes first.
pub fn open_menu(s: &mut Session, viewport: &str, id: &str) -> Result<Vec<String>, String> {
    close_menu(s, viewport)?;
    click(s, viewport, id, "right", &[])?;
    let tree = wait_tree(s, viewport, "the item menu", |t| !menu_entries(t).is_empty()).map_err(|e| {
        // The ids the window draws now tell what it showed instead of the menu
        let ids: Vec<String> = s.client.inspect(viewport).map_or_else(
            |why| vec![why],
            |t| {
                t["nodes"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|n| n["id"].as_str().map(str::to_owned))
                    .collect()
            },
        );
        format!("{e}; the window draws {ids:?}")
    })?;
    Ok(menu_entries(&tree))
}

/// Right-clicks a row, opens its `list` (`open` or `copy`) and returns the entries of that list.
pub fn open_list(s: &mut Session, viewport: &str, id: &str, list: &str) -> Result<Vec<String>, String> {
    open_menu(s, viewport, id)?;
    press(s, viewport, &format!("s-hist-menu-{list}"))?;
    // Only the two lists exist; the copy list's entries start with `copy`, the open list's with `open`
    let prefix = if list == "copy" { "copy" } else { "open" };
    // The list replaces the top level: its entries all start with the list's name
    let tree = wait_tree(s, viewport, "the list", |t| {
        let entries = menu_entries(t);
        !entries.is_empty() && entries.iter().all(|e| e.starts_with(prefix))
    })?;
    Ok(menu_entries(&tree))
}

/// Chooses an entry of the item menu of a row, opening its list first when it lives in one.
pub fn choose(s: &mut Session, viewport: &str, row: &str, entry: &str) -> Result<(), String> {
    open_menu(s, viewport, row)?;
    // An entry of the Open or Copy list needs its list opened first
    if let Some(list) = list_of(entry) {
        press(s, viewport, &format!("s-hist-menu-{list}"))?;
    }
    press(s, viewport, &format!("s-hist-act-{entry}"))
}

/// The launcher call the app made after the first `before` ones, once there is one.
pub fn next_shell(s: &mut Session, before: usize) -> Result<ShellCall, String> {
    // Poll the launcher fake until it holds one more call
    wait_for(Duration::from_secs(10), "a shell call", || {
        let log = shell_log(&mut s.client).ok()?;
        (log.len() > before).then(|| log[log.len() - 1].clone())
    })
}

/// How many launcher calls the app made so far.
pub fn shell_count(s: &mut Session) -> usize {
    shell_log(&mut s.client).map_or(0, |log| log.len())
}

/// Waits until the clipboard text is exactly `want`.
pub fn expect_clipboard(s: &mut Session, want: &str) -> Result<(), String> {
    let mut last = None;
    // Poll the clipboard fake until it holds the wanted text
    wait_for(Duration::from_secs(5), &format!("clipboard `{want}`"), || {
        last = read_clipboard(&mut s.client).ok().and_then(|c| c.text);
        (last.as_deref() == Some(want)).then_some(())
    })
    .map_err(|e| format!("{e}; the clipboard holds {last:?}"))
}

/// Waits until the clipboard holds a picture and returns what it holds.
pub fn wait_for_image(s: &mut Session) -> Result<sx_e2e_client::pipeline::ClipboardView, String> {
    // Poll the clipboard fake until it holds a picture
    wait_for(Duration::from_secs(5), "a picture on the clipboard", || {
        read_clipboard(&mut s.client).ok().filter(|c| c.has_image)
    })
}
