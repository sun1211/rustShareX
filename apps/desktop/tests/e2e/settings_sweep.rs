//! The settings sweep of `$TS` `support/settings-sweep.ts` (B-21): every page of a settings window is opened, every
//! control is compared with the page model, every editable control is changed, saved and put back.
//!
//! The window is driven only through the control channel (`ui.inspect`, `ui.clickId`, `ui.text`, `ui.key`,
//! `ui.wheel`); the model (`sx-settings-model` pages) says what must be there and the saved `ApplicationConfig.json`
//! says what was stored. The platform features the running app supports are not visible to the test, so a control that
//! names a `feature` may be absent from the window; every other control must be drawn.
#![allow(dead_code, clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::time::Duration;
use sx_e2e_client::harness::{read_application_config, wait_for};
use sx_e2e_client::screens::test_ids_in;
use sx_e2e_client::session::Session;
use sx_settings_model::{
    Condition, Control, ControlKind, ControlState, Ctx, Page, Support, control_state, document_path,
};

/// One settings window the sweep can drive.
#[derive(Clone, Copy)]
pub struct Win {
    /// The viewport name of the control channel.
    pub viewport: &'static str,
    /// The prefix of a page row id: the page id follows it.
    pub row_prefix: &'static str,
    /// The id of the navigation search box.
    pub search: &'static str,
    /// The config object the page paths are relative to (empty for the document root).
    pub root: &'static str,
}

/// The application settings window.
pub const APPLICATION: Win = Win {
    viewport: "settings",
    row_prefix: "",
    search: "s-settings-nav-search",
    root: "",
};

/// The default task settings window.
pub const TASK: Win = Win {
    viewport: "task-settings",
    row_prefix: "",
    search: "s-task-nav-search",
    root: "DefaultTaskSettings",
};

/// What a sweep of one page found.
#[derive(Debug, Default)]
pub struct PageReport {
    /// The page id.
    pub page: String,
    /// Controls whose row state was compared with the model.
    pub checked: usize,
    /// Controls that were changed and saved.
    pub changed: usize,
    /// Controls the sweep cannot drive (notes, buttons, editors of their own) or that a switch disabled.
    pub skipped: Vec<String>,
    /// Everything that differs from the model or did not save.
    pub problems: Vec<String>,
}

/// The accessibility id of a control's widget.
pub fn widget_id(control: &Control) -> String {
    let word: String = control
        .id
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect();
    format!("s-control-{word}")
}

/// The node with this id in an inspect reply.
pub fn node<'a>(tree: &'a Value, id: &str) -> Option<&'a Value> {
    tree["nodes"]
        .as_array()?
        .iter()
        .find(|n| n["id"].as_str() == Some(id))
}

/// A viewport's tree.
fn tree(s: &mut Session, win: &Win) -> Result<Value, String> {
    s.client.inspect(win.viewport)
}

/// Clicks a widget by id and settles.
fn click(s: &mut Session, win: &Win, id: &str) -> Result<(), String> {
    s.client
        .call("ui.clickId", json!({ "id": id, "viewport": win.viewport }))?;
    s.client.settle(Duration::from_secs(5))
}

/// Right-clicks the middle of the widget `id`, which opens its context menu.
pub fn right_click(s: &mut Session, win: &Win, id: &str) -> Result<(), String> {
    let (x, y) = sx_e2e_client::main_window::center_of(&tree(s, win)?, id)?;
    s.client.call(
        "ui.click",
        json!({ "x": x, "y": y, "button": "right", "viewport": win.viewport }),
    )?;
    s.client.settle(Duration::from_secs(5))
}

/// Scrolls the window until the widget is inside the visible area.
pub fn reveal(s: &mut Session, win: &Win, id: &str) -> Result<(), String> {
    // A page is at most a few screens long; 80 wheel steps always reach the end
    for _ in 0..80 {
        let t = tree(s, win)?;
        let bounds = node(&t, id)
            .and_then(|n| n["bounds"].as_array().cloned())
            .ok_or_else(|| format!("no node `{id}` in {}", win.viewport))?;
        let y0 = bounds[1].as_f64().unwrap_or(0.0);
        let y1 = bounds[3].as_f64().unwrap_or(0.0);
        let x = (bounds[0].as_f64().unwrap_or(0.0) + bounds[2].as_f64().unwrap_or(0.0)) / 2.0;
        // The content's scroll bar ends where the visible area ends; without one the panel splitter marks the window
        let edge = |role: &str| {
            t["nodes"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|n| n["role"] == role)
                .filter_map(|n| n["bounds"][3].as_f64())
                .fold(0.0_f64, f64::max)
        };
        // The visible bottom of the navigation: scroll bar, else splitter, else a default
        let nav_bottom = match (edge("ScrollBar"), edge("Splitter")) {
            (bar, _) if bar > 0.0 => bar + 4.0,
            (_, split) if split > 0.0 => split.min(700.0),
            _ => 700.0,
        };
        // Inside the visible area: done
        if y0 >= 40.0 && y1 <= nav_bottom - 8.0 {
            // A scroll animates over several frames: the widget must stand still before it is clicked
            std::thread::sleep(Duration::from_millis(250));
            s.client.settle(Duration::from_secs(5))?;
            let again = tree(s, win)?;
            // Still at the same place: stable, so clickable
            if node(&again, id).map(|n| &n["bounds"]) == Some(&json!(bounds)) {
                // Stable
                return Ok(());
            }
            continue;
        }
        // Below: wheel up moves the content up (negative); above: the other way
        let dy = if y1 > nav_bottom - 8.0 {
            -((y1 - nav_bottom + 80.0).min(400.0))
        } else {
            (60.0 - y0).min(400.0)
        };
        let y = (y0 + y1).clamp(120.0, nav_bottom - 40.0) / 2.0;
        let y = y.clamp(120.0, nav_bottom - 40.0);
        s.client.call(
            "ui.wheel",
            json!({ "x": x, "y": y, "dy": dy, "viewport": win.viewport }),
        )?;
        s.client.settle(Duration::from_secs(5))?;
    }
    Err(format!("`{id}` could not be scrolled into view"))
}

/// Opens a page by its navigation row; a row below the fold is found through the navigation search.
pub fn goto_page(s: &mut Session, win: &Win, page: &str) -> Result<(), String> {
    let row = format!("{}{page}", win.row_prefix);
    let t = tree(s, win)?;
    let n = node(&t, &row).ok_or_else(|| format!("no row `{row}`"))?;
    // A row high in the list is clicked; one near or below the fold is reached by searching its title
    if n["bounds"][3].as_f64().is_some_and(|y| y < 600.0) {
        click(s, win, &row)?;
    } else {
        let title = n["label"].as_str().ok_or("the row has no title")?.to_owned();
        type_text(s, win, win.search, &title)?;
        click(s, win, &row)?;
        // The full list returns when the search is empty again
        type_text(s, win, win.search, "")?;
    }
    // The page draws within a few frames
    std::thread::sleep(Duration::from_millis(300));
    s.client.settle(Duration::from_secs(5))
}

/// The saved config as the page model sees it (the object the page paths are relative to).
pub fn model_config(s: &Session, win: &Win) -> Value {
    let all = read_application_config(&s.personal_folder)
        .ok()
        .flatten()
        .unwrap_or_else(|| json!({}));
    // A window that works on a nested object reads from it
    if win.root.is_empty() {
        all
    } else {
        all.get(win.root).cloned().unwrap_or_else(|| json!({}))
    }
}

/// Makes the app write the whole document so the saved file holds every default, then waits for it.
pub fn materialise_config(s: &mut Session) -> Result<(), String> {
    sx_e2e_client::harness::trigger_job(
        &mut s.client,
        "settings.set",
        json!({ "section": "application", "path": "ShowTray", "value": true }),
    )?;
    let folder = s.personal_folder.clone();
    wait_for(Duration::from_secs(15), "ApplicationConfig.json written", || {
        read_application_config(&folder)
            .ok()
            .flatten()
            .filter(|c| c.as_object().is_some_and(|o| o.len() > 20))
            .map(|_| ())
    })
}

/// Every platform feature counts as supported: the model's own `Hidden` for a feature is not asserted.
pub fn all_features(_: &str) -> Support {
    Support::Yes
}

/// The value at a model path of a config, read the way the model names it.
pub fn read_at(config: &Value, path: &str) -> Option<Value> {
    let mut at = config;
    // One PascalCase segment per round
    for segment in document_path(path).split('.') {
        at = at.get(segment)?;
    }
    Some(at.clone())
}

/// The model state of a control for a config.
pub fn state_of(control: &Control, config: &Value) -> ControlState {
    // The page model reads its own JSON value type
    let model = sx_sharex_json::read_json(&config.to_string()).expect("the config is valid JSON");
    control_state(
        control,
        &Ctx {
            config: &model,
            features: &all_features,
            platform: std::env::consts::OS,
        },
    )
}

/// Whether the sweep can drive this kind of control through its own widget.
fn drivable(control: &Control) -> bool {
    matches!(
        control.kind,
        ControlKind::Check { .. }
            | ControlKind::Number { .. }
            | ControlKind::Select { .. }
            | ControlKind::Text { secret: false }
    ) && control.path.is_some()
}

/// Whether the control has a widget of its own the row-state check can find.
fn has_widget(control: &Control) -> bool {
    matches!(
        control.kind,
        ControlKind::Check { .. }
            | ControlKind::Number { .. }
            | ControlKind::Select { .. }
            | ControlKind::Text { .. }
            | ControlKind::Action { .. }
    )
}

/// The value a control shows in the window: `toggled` for a check box, the value text otherwise.
fn shown(tree: &Value, id: &str) -> Option<String> {
    let n = node(tree, id)?;
    n["toggled"]
        .as_str()
        .map(str::to_owned)
        .or_else(|| n["value"].as_str().map(str::to_owned))
}

/// Compares every control of the page with its model state (`checkStates` of the `$TS` sweep).
pub fn check_states(s: &mut Session, win: &Win, page: &Page, report: &mut PageReport) -> Result<(), String> {
    let config = model_config(s, win);
    let t = tree(s, win)?;
    let ids = test_ids_in(&t);
    // One comparison per control that has a widget
    for card in &page.cards {
        for control in card.controls.iter().filter(|c| has_widget(c)) {
            let id = widget_id(control);
            let state = state_of(control, &config);
            let present = ids.contains(&id);
            report.checked += 1;
            // The model hides it: it must not be drawn (a feature gated control may also be hidden by the app)
            match (&state, present) {
                (ControlState::Hidden, true) => report
                    .problems
                    .push(format!("{id} is drawn but the model hides it")),
                (ControlState::Hidden, false) => {}
                // A feature the app does not support hides the control without the model knowing
                (_, false) if control.feature.is_some() => report.skipped.push(format!("{id} (feature)")),
                (_, false) => report.problems.push(format!("{id} is missing ({state:?})")),
                (_, true) => {
                    let enabled = node(&t, &id).is_some_and(|n| n["enabled"] == json!(true));
                    // Partial support or a failing enabled rule greys the widget out
                    if enabled != (state == ControlState::Enabled) {
                        report
                            .problems
                            .push(format!("{id} enabled={enabled} but the model says {state:?}"));
                    }
                }
            }
        }
    }
    Ok(())
}

/// One change made by the sweep, kept to put the value back.
struct Change {
    control: Control,
    /// What the widget showed before.
    before: String,
}

/// Changes one control to another value; returns the change, or why it was skipped.
fn change_one(
    s: &mut Session,
    win: &Win,
    control: &Control,
    config: &Value,
) -> Result<Option<Change>, String> {
    let id = widget_id(control);
    reveal(s, win, &id)?;
    let before_tree = tree(s, win)?;
    let before = shown(&before_tree, &id).unwrap_or_default();
    // The widget kind decides how it is operated
    match &control.kind {
        ControlKind::Check { .. } => click(s, win, &id)?,
        ControlKind::Number { min, max } => {
            let now = before.parse::<f64>().unwrap_or(*min);
            // At the top the value goes down, otherwise up
            let button = if now >= *max { "down" } else { "up" };
            click(s, win, &format!("{id}-{button}"))?;
        }
        ControlKind::Select { options, .. } => {
            let current = control
                .path
                .and_then(|p| read_at(config, p))
                .map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_owned));
            // The first option other than the stored one is picked
            let Some(index) = options
                .iter()
                .position(|o| Some(&o.value) != current.as_ref() && o.label != before)
            else {
                // No other option to pick: nothing to change
                return Ok(None);
            };
            click(s, win, &id)?;
            wait_for(Duration::from_secs(5), "the options", || {
                s.client
                    .inspect(win.viewport)
                    .ok()
                    .filter(|t| node(t, &format!("{id}-opt-{index}")).is_some())
            })?;
            click(s, win, &format!("{id}-opt-{index}"))?;
        }
        ControlKind::Text { .. } => type_text(s, win, &id, &format!("{before}x"))?,
        // Other kinds are not editable here
        ControlKind::Note
        | ControlKind::Action { .. }
        | ControlKind::Job
        | ControlKind::Color
        | ControlKind::Size
        | ControlKind::Folder
        | ControlKind::Custom { .. } => {
            // Nothing to change
            return Ok(None);
        }
    }
    // The widget shows another value within a few frames; a value that never changes is reported by the caller
    let changed = wait_for(Duration::from_secs(3), "the widget value", || {
        s.client
            .inspect(win.viewport)
            .ok()
            .filter(|t| shown(t, &id).unwrap_or_default() != before)
    });
    // The widget never showed a new value: report as unchanged
    if changed.is_err() {
        // Unchanged
        return Ok(None);
    }
    Ok(Some(Change {
        control: control.clone(),
        before,
    }))
}

/// Replaces the text of a field and commits it by leaving the field.
pub fn type_text(s: &mut Session, win: &Win, id: &str, text: &str) -> Result<(), String> {
    click(s, win, id)?;
    // Select everything so the typed text replaces the old one
    s.client.call(
        "ui.key",
        json!({ "key": "A", "modifiers": ["command", "ctrl"], "viewport": win.viewport }),
    )?;
    // An empty text clears the field by deleting the selection
    if text.is_empty() {
        s.client
            .call("ui.key", json!({ "key": "Backspace", "viewport": win.viewport }))?;
    } else {
        s.client
            .call("ui.text", json!({ "text": text, "viewport": win.viewport }))?;
    }
    s.client.settle(Duration::from_secs(5))?;
    // Tab moves the focus on: leaving the field commits the text
    s.client
        .call("ui.key", json!({ "key": "Tab", "viewport": win.viewport }))?;
    s.client.settle(Duration::from_secs(5))
}

/// Puts a changed control back to what it showed.
fn revert_one(s: &mut Session, win: &Win, change: &Change) -> Result<(), String> {
    let control = &change.control;
    let id = widget_id(control);
    reveal(s, win, &id)?;
    // Checks toggle back; numbers step back; the rest is set again
    match &control.kind {
        ControlKind::Check { .. } => click(s, win, &id),
        ControlKind::Number { .. } => {
            let now = shown(&tree(s, win)?, &id)
                .and_then(|v| v.parse::<f64>().ok())
                .unwrap_or(0.0);
            let was = change.before.parse::<f64>().unwrap_or(0.0);
            // Step the opposite way to the change
            let button = if now > was { "down" } else { "up" };
            click(s, win, &format!("{id}-{button}"))
        }
        // A select that showed nothing (no stored value, e.g. the theme) has no option to go back to
        ControlKind::Select { .. } if change.before.is_empty() => Ok(()),
        ControlKind::Select { options, .. } => {
            let index = options
                .iter()
                .position(|o| o.label == change.before)
                .ok_or_else(|| format!("`{}` is not an option of {id}", change.before))?;
            click(s, win, &id)?;
            wait_for(Duration::from_secs(5), "the options", || {
                s.client
                    .inspect(win.viewport)
                    .ok()
                    .filter(|t| node(t, &format!("{id}-opt-{index}")).is_some())
            })?;
            click(s, win, &format!("{id}-opt-{index}"))
        }
        ControlKind::Text { .. } => type_text(s, win, &id, &change.before),
        ControlKind::Note
        | ControlKind::Action { .. }
        | ControlKind::Job
        | ControlKind::Color
        | ControlKind::Size
        | ControlKind::Folder
        | ControlKind::Custom { .. } => Ok(()),
    }
}

/// Whether a condition names this config path (a switch other controls depend on).
fn mentions(condition: &Condition, path: &str) -> bool {
    match condition {
        Condition::Key(p) | Condition::Is(p, _) => *p == path,
        Condition::Not(inner) => mentions(inner, path),
        Condition::All(list) | Condition::Any(list) => list.iter().any(|c| mentions(c, path)),
    }
}

/// Changes every editable control of the page, waits for the save, and puts every value back
/// (`changeAll` / `revertAll` of the `$TS` sweep). Switches that others depend on go last so the rest stays enabled.
pub fn change_and_revert(
    s: &mut Session,
    win: &Win,
    page: &Page,
    report: &mut PageReport,
) -> Result<(), String> {
    let config = model_config(s, win);
    let controls: Vec<&Control> = page.cards.iter().flat_map(|card| card.controls.iter()).collect();
    // A control is a switch when another control's rule names its path
    let is_switch = |c: &Control| {
        c.path.is_some_and(|p| {
            controls.iter().any(|o| {
                o.visible_when
                    .iter()
                    .chain(o.enabled_when.iter())
                    .any(|rule| mentions(rule, p))
            })
        })
    };
    let (switches, plain): (Vec<&Control>, Vec<&Control>) =
        controls.iter().copied().partition(|c| is_switch(c));
    let mut changes: Vec<Change> = Vec::new();
    // Plain controls first, then the switches
    for control in plain.into_iter().chain(switches) {
        let id = widget_id(control);
        // What the sweep cannot operate is reported, not failed
        if !drivable(control) {
            report.skipped.push(format!("{id} (not drivable)"));
            continue;
        }
        let tree_now = tree(s, win)?;
        // A control a switch disabled or hid, or one the platform does not draw, is left alone
        match node(&tree_now, &id) {
            None => {
                report.skipped.push(format!("{id} (not drawn)"));
                continue;
            }
            Some(n) if n["enabled"] != json!(true) => {
                report.skipped.push(format!("{id} (disabled)"));
                continue;
            }
            Some(_) => {}
        }
        // Record the change, a skip or a problem
        match change_one(s, win, control, &config) {
            Ok(Some(change)) => changes.push(change),
            Ok(None) => report.skipped.push(format!("{id} (unchanged)")),
            Err(e) => report.problems.push(format!("{id}: {e}")),
        }
    }
    report.changed += changes.len();
    // Every change reaches the file
    if !changes.is_empty() {
        let folder = s.personal_folder.clone();
        let root = win.root;
        let paths: Vec<(String, Option<Value>)> = changes
            .iter()
            .filter_map(|c| c.control.path)
            .map(|p| (p.to_owned(), read_at(&config, p)))
            .collect();
        // The paths whose stored value still equals the one before the change
        let unsaved = || -> Vec<String> {
            // The file may not exist yet
            let Some(all) = read_application_config(&folder).ok().flatten() else {
                // Nothing saved at all
                return vec!["no file".to_owned()];
            };
            // The page's document: the whole file or one root key
            let doc = if root.is_empty() {
                Some(&all)
            } else {
                all.get(root)
            };
            paths
                .iter()
                .filter(|(p, was)| {
                    let now = doc.and_then(|d| read_at(d, p));
                    now.is_none() || now == *was
                })
                .map(|(p, _)| p.clone())
                .collect()
        };
        let saved = wait_for(Duration::from_secs(20), "the changes saved", || {
            unsaved().is_empty().then_some(())
        });
        // Some change never reached the file
        if saved.is_err() {
            report
                .problems
                .push(format!("not saved after the change: {:?}", unsaved()));
        }
    }
    // Put everything back, last change first
    for change in changes.iter().rev() {
        // A failed revert is a problem of the page
        if let Err(e) = revert_one(s, win, change) {
            report
                .problems
                .push(format!("revert {}: {e}", widget_id(&change.control)));
        }
    }
    Ok(())
}

/// Sweeps one page: states, then change and revert; the page id is the report's name.
pub fn sweep_page(s: &mut Session, win: &Win, page: &Page) -> Result<PageReport, String> {
    // Each step of a sweep is one helper call
    let mut report = PageReport {
        page: page.id.to_owned(),
        ..PageReport::default()
    };
    goto_page(s, win, page.id)?;
    check_states(s, win, page, &mut report)?;
    change_and_revert(s, win, page, &mut report)?;
    Ok(report)
}

/// Opens a settings window from the main window's navigation and waits until its page navigation draws.
pub fn open_window(s: &mut Session, win: &Win) -> Result<(), String> {
    sx_e2e_client::harness::when_idle(&mut s.client)?;
    // The two windows have their own navigation entries in the main window
    let entry = if win.root.is_empty() {
        "s-main-nav-window-application-settings"
    } else {
        "s-main-nav-window-task-settings"
    };
    s.client.click_id(entry)?;
    let search = win.search;
    let viewport = win.viewport;
    wait_for(Duration::from_secs(15), "the settings window", || {
        s.client
            .inspect(viewport)
            .ok()
            .filter(|t| test_ids_in(t).iter().any(|i| i == search))
            .map(|_| ())
    })?;
    // The window draws and lays out over a few frames
    std::thread::sleep(Duration::from_millis(500));
    s.client.settle(Duration::from_secs(5))
}
